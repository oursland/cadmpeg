// SPDX-License-Identifier: Apache-2.0
//! The sheet-metal unfold (`moUnFold_c`) and fold (`moFold_c`) as their
//! object streams state them: the bend identities, the fixed face, the flag,
//! and the values an unfold writes after its feature component
//! (`docs/formats/sldprt.md` §2, sheet metal).

use cadmpeg_core::decode::DecodeContext;
use cadmpeg_core::CodecError;

use super::profiles::ExactProfiles;
use super::scalars::feature_object_name;
use super::terminations::declared_single_face_path;
use crate::records::{FeatureHistory, FeatureInputComponentPathEntry, FeatureInputLane};

pub(crate) const UNFOLD_CLASS: &str = "moUnFold_c";
pub(crate) const FOLD_CLASS: &str = "moFold_c";

/// What the lanes that hold one unfold or fold agree that it states.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fold {
    /// The history record of the unfold or fold.
    pub(crate) feature: String,
    /// Whether the record is an unfold.
    pub(crate) unfold: bool,
    /// What its lanes agree on, or `None` where no lane holds it or they
    /// disagree.
    pub(crate) stated: Option<Stated>,
}

/// The values one unfold or fold stores.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stated {
    /// The bend identities, in stream order.
    pub(crate) bends: Vec<u16>,
    /// Whether each bend identity is listed by exactly one sheet-metal
    /// component of every lane that holds the record.
    pub(crate) bends_listed: bool,
    /// The component path of the fixed face, where the record writes its
    /// face object and the path is read.
    pub(crate) fixed: Option<Vec<FeatureInputComponentPathEntry>>,
    /// The u32 flag after the fixed face.
    pub(crate) flag: u32,
    /// The sixteen f64 and the f64 an unfold writes after its feature
    /// component.
    pub(crate) tail: Option<(Vec<f64>, f64)>,
}

/// The unfolds and folds of `histories`, with what the lanes of `lanes` that
/// hold each object agree on, as the walks kept in `exact` read them.
pub(crate) fn read(
    ctx: &DecodeContext<'_>,
    histories: &[FeatureHistory],
    lanes: &[FeatureInputLane],
    exact: &ExactProfiles,
) -> Result<Vec<Fold>, CodecError> {
    let mut folds = Vec::new();
    for feature in histories.iter().flat_map(|history| &history.features) {
        let unfold = match feature.input_class.as_deref() {
            Some(UNFOLD_CLASS) => true,
            Some(FOLD_CLASS) => false,
            _ => continue,
        };
        let mut readings = Vec::new();
        if let Some(object) = feature.source_value() {
            for lane in lanes
                .iter()
                .filter(|lane| feature_object_name(feature, lane).is_some())
            {
                readings.push(match exact.fold(&lane.id, object) {
                    Some((walked, lists)) => Some(stated(ctx, lane, walked, lists)?),
                    None => None,
                });
            }
        }
        let stated = match readings.split_first() {
            Some((Some(first), rest)) if rest.iter().all(|other| other.as_ref() == Some(first)) => {
                Some(first.clone())
            }
            _ => None,
        };
        folds.push(Fold {
            feature: feature.id.clone(),
            unfold,
            stated,
        });
    }
    Ok(folds)
}

/// Whether `bends` holds an identity and each of its identities is in
/// exactly one of `lists`.
fn listed(bends: &[u16], lists: &[Vec<u16>]) -> bool {
    !bends.is_empty()
        && bends
            .iter()
            .all(|bend| lists.iter().filter(|list| list.contains(bend)).count() == 1)
}

/// What `walked` states in `lane`, whose sheet-metal components list `lists`.
fn stated(
    ctx: &DecodeContext<'_>,
    lane: &FeatureInputLane,
    walked: &crate::carchive::reader::WalkedFold,
    lists: &[Vec<u16>],
) -> Result<Stated, CodecError> {
    let bends_listed = listed(&walked.bends, lists);
    let fixed = match walked.face {
        Some((start, end)) => {
            declared_single_face_path(ctx, &lane.native_payload, start, end)?.map(|(_, path)| path)
        }
        None => None,
    };
    Ok(Stated {
        bends: walked.bends.clone(),
        bends_listed,
        fixed,
        flag: walked.flag,
        tail: walked
            .unfold
            .as_ref()
            .map(|tail| (tail.transform.clone(), tail.value)),
    })
}

#[cfg(test)]
mod tests;
