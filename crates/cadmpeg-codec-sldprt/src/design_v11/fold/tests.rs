// SPDX-License-Identifier: Apache-2.0
//! Tests for the `fold` module.

use cadmpeg_ir::design::dimension::Dimension;
use cadmpeg_ir::design::ids::FeatureId;
use cadmpeg_ir::design::ops::sheet_metal::{BendSet, SheetMetalKind};
use cadmpeg_ir::design::options::NativeOption;
use cadmpeg_ir::design::selection::{Anchor, Picks, SetSelection};

use super::{notes, outcome, Folded, Outcome};
use crate::loss::SldprtLossCode;
use crate::resolved_features::folds::{Fold, Stated};

fn fold(unfold: bool, bends: &[u16], bends_listed: bool) -> Fold {
    Fold {
        feature: "sldprt:history:feature#1:2".to_owned(),
        unfold,
        stated: Some(Stated {
            bends: bends.to_vec(),
            bends_listed,
            fixed: Some(Vec::new()),
            flag: u32::from(!unfold),
            tail: unfold.then(|| (vec![0.0; 16], 0.18)),
        }),
    }
}

fn face_selection() -> SetSelection {
    SetSelection {
        at: Anchor::Input,
        picks: Picks::Unread,
        native: None,
    }
}

fn names(bends: &BendSet) -> Vec<String> {
    let BendSet::Selected(selection) = bends else {
        panic!("the bends are selected");
    };
    assert_eq!(selection.picks, Picks::Unread);
    selection
        .native
        .as_ref()
        .expect("the bend identities are native names")
        .as_slice()
        .to_vec()
}

#[test]
fn an_unfold_whose_bends_are_listed_flattens_them_about_its_fixed_face() {
    let Outcome::Typed(kind, options) =
        outcome(&fold(true, &[2197, 1183], true), |_| Some(face_selection()))
    else {
        panic!("the unfold is typed");
    };
    let SheetMetalKind::Unfold { fixed, bends } = *kind else {
        panic!("the kind is an unfold");
    };
    assert!(fixed.is_some());
    assert_eq!(names(&bends.expect("bends")), ["2197", "1183"]);
    assert_eq!(
        options[&cadmpeg_ir::codec_name!("sldprt:fold_flag")],
        NativeOption::Integer(Dimension::Literal(0))
    );
    assert!(options.contains_key(&cadmpeg_ir::codec_name!("sldprt:unfold_transform")));
    assert!(options.contains_key(&cadmpeg_ir::codec_name!("sldprt:unfold_value")));
}

#[test]
fn a_fold_whose_bends_are_listed_folds_them_back() {
    let Outcome::Typed(kind, options) =
        outcome(&fold(false, &[1304], true), |_| Some(face_selection()))
    else {
        panic!("the fold is typed");
    };
    let SheetMetalKind::Refold { bends } = *kind else {
        panic!("the kind is a refold");
    };
    assert_eq!(names(&bends.expect("bends")), ["1304"]);
    assert_eq!(
        options[&cadmpeg_ir::codec_name!("sldprt:fold_flag")],
        NativeOption::Integer(Dimension::Literal(1))
    );
}

#[test]
fn an_unfold_with_an_unlisted_bend_stays_native_with_its_identities() {
    let Outcome::Native(options, _) =
        outcome(&fold(true, &[2197, 787], false), |_| Some(face_selection()))
    else {
        panic!("the unfold stays native");
    };
    assert_eq!(
        options[&cadmpeg_ir::codec_name!("sldprt:bend_identities")],
        NativeOption::List(vec![
            NativeOption::Integer(Dimension::Literal(2197)),
            NativeOption::Integer(Dimension::Literal(787)),
        ])
    );
}

#[test]
fn a_fold_whose_identities_repeat_stays_native() {
    assert!(matches!(
        outcome(
            &fold(false, &[1304, 1304], true),
            |_| Some(face_selection())
        ),
        Outcome::Native(..)
    ));
}

#[test]
fn a_fold_that_no_lane_reads_stays_native() {
    let unread = Fold {
        stated: None,
        ..fold(false, &[1304], true)
    };
    assert_eq!(
        outcome(&unread, |_| Some(face_selection())),
        Outcome::Native(
            cadmpeg_ir::design::options::NativeOptions::new(),
            "its lanes do not agree on its bends, or no lane reads it"
        )
    );
}

#[test]
fn an_unfold_whose_face_has_no_pick_states_no_fixed_face() {
    let Outcome::Typed(kind, _) = outcome(&fold(true, &[1183], true), |_| None) else {
        panic!("the unfold is typed");
    };
    let SheetMetalKind::Unfold { fixed, .. } = *kind else {
        panic!("the kind is an unfold");
    };
    assert!(fixed.is_none());
}

#[test]
fn native_and_typed_folds_each_charge_one_note() {
    let feature = |key: &str| FeatureId::mint(format!("sldprt:model:feature#{key}")).unwrap();
    assert!(notes(&Folded::default()).is_empty());
    let folded = Folded {
        unprojected: vec![(feature("1"), "why")],
        unnamed: vec![feature("2"), feature("3")],
        unfixed: vec![feature("2")],
    };
    let notes = notes(&folded);
    assert_eq!(notes.len(), 3);
    assert!(notes
        .iter()
        .all(|note| note.code == SldprtLossCode::DesignSheetFoldUnread.kind()));
    assert!(notes[0].message.contains("sldprt:model:feature#1 (why)"));
    assert!(notes[1]
        .message
        .starts_with("2 sheet-metal unfolds and folds"));
}
