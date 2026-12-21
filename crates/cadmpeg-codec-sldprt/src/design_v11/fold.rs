// SPDX-License-Identifier: Apache-2.0
//! Sheet-metal unfolds (`moUnFold_c`) and folds (`moFold_c`), typed as
//! `Unfold` and `Refold` (§6.6).
//!
//! The bends are the stored bend identities, as the native names of a
//! selection whose picks are unread. A record states the arm only where each
//! of its identities is listed by exactly one sheet-metal component of the
//! part, and stays native with its identities as a native option otherwise.
//! The fixed face of an unfold is its stored face reference. The flag and an
//! unfold's sixteen f64 and f64 are native options (CADIR v11 part 11, A.82).

use cadmpeg_ir::design::dimension::Dimension;
use cadmpeg_ir::design::feature::{Feature, FeatureOperation};
use cadmpeg_ir::design::ids::FeatureId;
use cadmpeg_ir::design::ops::sheet_metal::{BendSet, SheetMetal, SheetMetalKind};
use cadmpeg_ir::design::options::{NativeOption, NativeOptions};
use cadmpeg_ir::design::selection::{Anchor, Members, Picks, SetSelection};
use cadmpeg_ir::report::loss::LossNote;
use cadmpeg_ir::scalar::FiniteReal;

use super::convert::face_pick;
use super::swept::Context;
use crate::loss::{named, SldprtLossCode};
use crate::records::FeatureInputComponentPathEntry;
use crate::resolved_features::folds::{Fold, Stated};

/// What typing the unfolds and folds states.
#[derive(Default)]
pub(super) struct Folded {
    /// The unfolds and folds left native, with the reason.
    pub(super) unprojected: Vec<(FeatureId, &'static str)>,
    /// The typed unfolds and folds, whose bend faces are not named.
    pub(super) unnamed: Vec<FeatureId>,
    /// The typed unfolds whose fixed face has no pick.
    pub(super) unfixed: Vec<FeatureId>,
}

/// What one unfold or fold becomes.
#[derive(Debug, PartialEq)]
enum Outcome {
    /// The typed operation, with the native options it adds.
    Typed(Box<SheetMetalKind>, NativeOptions),
    /// The native operation, with the native options it adds and the reason.
    Native(NativeOptions, &'static str),
}

/// Type each native unfold and fold of `features` whose bends the object
/// stream states.
pub(super) fn project(features: &mut [Feature], context: &Context<'_>, folds: &[Fold]) -> Folded {
    let mut out = Folded::default();
    for fold in folds {
        let Some(feature) = features.iter_mut().find(|feature| {
            feature
                .native_ref
                .as_ref()
                .map(cadmpeg_ir::ids::Identity::as_str)
                == Some(fold.feature.as_str())
        }) else {
            continue;
        };
        let FeatureOperation::Native {
            native_options,
            source_settings,
            ..
        } = &mut feature.definition.operation
        else {
            continue;
        };
        let id = feature.id.clone();
        match outcome(fold, |path| {
            let pick = face_pick(&id, path, context)?;
            Some(SetSelection {
                at: Anchor::Input,
                picks: Picks::Named(Members::new(vec![pick]).ok()?),
                native: None,
            })
        }) {
            Outcome::Native(options, why) => {
                native_options.extend(options);
                out.unprojected.push((id, why));
            }
            Outcome::Typed(kind, options) => {
                if matches!(*kind, SheetMetalKind::Unfold { fixed: None, .. }) {
                    out.unfixed.push(id.clone());
                }
                let mut native_options = std::mem::take(native_options);
                native_options.extend(options);
                let source_settings = std::mem::take(source_settings);
                feature.definition.operation = FeatureOperation::SheetMetal(Box::new(SheetMetal {
                    kind: *kind,
                    native_options,
                    source_settings,
                }));
                out.unnamed.push(id);
            }
        }
    }
    out
}

/// What `fold` becomes, with `fixed` the selection of the face whose component
/// path an unfold stores.
fn outcome(
    fold: &Fold,
    fixed: impl FnOnce(&[FeatureInputComponentPathEntry]) -> Option<SetSelection>,
) -> Outcome {
    let Some(stated) = &fold.stated else {
        return Outcome::Native(
            NativeOptions::new(),
            "its lanes do not agree on its bends, or no lane reads it",
        );
    };
    let mut options = stated_options(stated);
    let bends = bends(stated);
    let Some(bends) = bends.filter(|_| stated.bends_listed) else {
        options.insert(
            cadmpeg_ir::codec_name!("sldprt:bend_identities"),
            NativeOption::List(
                stated
                    .bends
                    .iter()
                    .map(|&bend| NativeOption::Integer(Dimension::Literal(i64::from(bend))))
                    .collect(),
            ),
        );
        return Outcome::Native(
            options,
            "a bend identity is not listed by exactly one sheet-metal component",
        );
    };
    let kind = if fold.unfold {
        SheetMetalKind::Unfold {
            fixed: stated.fixed.as_deref().and_then(fixed),
            bends: Some(bends),
        }
    } else {
        SheetMetalKind::Refold { bends: Some(bends) }
    };
    Outcome::Typed(Box::new(kind), options)
}

/// The bends of `stated`: a selection whose picks are unread and whose native
/// names are the bend identities, in stream order. `None` where an identity
/// repeats.
fn bends(stated: &Stated) -> Option<BendSet> {
    let names = stated.bends.iter().map(u16::to_string).collect::<Vec<_>>();
    Some(BendSet::Selected(SetSelection {
        at: Anchor::Input,
        picks: Picks::Unread,
        native: Some(names.try_into().ok()?),
    }))
}

/// The flag of `stated`, and an unfold's sixteen f64 and f64, as native
/// options.
fn stated_options(stated: &Stated) -> NativeOptions {
    let mut options = NativeOptions::new();
    options.insert(
        cadmpeg_ir::codec_name!("sldprt:fold_flag"),
        NativeOption::Integer(Dimension::Literal(i64::from(stated.flag))),
    );
    if let Some((transform, value)) = &stated.tail {
        let reals = transform
            .iter()
            .map(|&value| {
                FiniteReal::new(value).map(|real| NativeOption::Real(Dimension::Literal(real)))
            })
            .collect::<Option<Vec<_>>>();
        if let Some(reals) = reals {
            options.insert(
                cadmpeg_ir::codec_name!("sldprt:unfold_transform"),
                NativeOption::List(reals),
            );
        }
        if let Some(value) = FiniteReal::new(*value) {
            options.insert(
                cadmpeg_ir::codec_name!("sldprt:unfold_value"),
                NativeOption::Real(Dimension::Literal(value)),
            );
        }
    }
    options
}

/// The notes naming the unfolds and folds that stay native, with why, and the
/// typed ones whose bend faces or fixed face have no pick.
pub(super) fn notes(folded: &Folded) -> Vec<LossNote> {
    let mut notes = Vec::new();
    if !folded.unprojected.is_empty() {
        let shown = folded
            .unprojected
            .iter()
            .map(|(feature, why)| format!("{} ({why})", feature.as_str()))
            .collect::<Vec<_>>();
        notes.push(SldprtLossCode::DesignSheetFoldUnread.note(format!(
            "{} sheet-metal unfolds and folds stay native: {}",
            shown.len(),
            named(&shown)
        )));
    }
    if !folded.unnamed.is_empty() {
        let shown = folded
            .unnamed
            .iter()
            .map(FeatureId::as_str)
            .collect::<Vec<_>>();
        notes.push(SldprtLossCode::DesignSheetFoldUnread.note(format!(
            "{} sheet-metal unfolds and folds name their bends by bend identity, not by face: {}",
            shown.len(),
            named(&shown)
        )));
    }
    if !folded.unfixed.is_empty() {
        let shown = folded
            .unfixed
            .iter()
            .map(FeatureId::as_str)
            .collect::<Vec<_>>();
        notes.push(SldprtLossCode::DesignSheetFoldUnread.note(format!(
            "{} sheet-metal unfolds do not state their fixed face: {}",
            shown.len(),
            named(&shown)
        )));
    }
    notes
}

#[cfg(test)]
mod tests;
