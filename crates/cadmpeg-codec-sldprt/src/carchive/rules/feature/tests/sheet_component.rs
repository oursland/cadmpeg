//! The bend identities a sheet-metal component lists.

use crate::carchive::rules::feature::sheet_component_bends;
use crate::test_support::carchive::reader_over;
use cadmpeg_core::decode::{DecodeArena, DecodeContext, DecodePolicy};

/// Eight zero bytes, the u16 count of `bends`, the bends and the u32 `1` that
/// follows them in an edge flange's component.
fn listed(bends: &[u16]) -> Vec<u8> {
    let mut bytes = vec![0; 8];
    bytes.extend(u16::try_from(bends.len()).unwrap().to_le_bytes());
    for bend in bends {
        bytes.extend(bend.to_le_bytes());
    }
    bytes.extend(1_u32.to_le_bytes());
    bytes
}

fn bends(bytes: &[u8]) -> Option<Vec<u16>> {
    let arena = DecodeArena::new();
    let (ctx, _root) =
        DecodeContext::from_root_bytes(bytes, &arena, &DecodePolicy::desktop()).expect("context");
    let reader = reader_over(&ctx, bytes);
    sheet_component_bends(&reader, 0)
}

#[test]
fn a_component_lists_the_bend_identities_after_eight_zero_bytes() {
    assert_eq!(bends(&listed(&[1183])), Some(vec![1183]));
    assert_eq!(bends(&listed(&[1308, 1353])), Some(vec![1308, 1353]));
}

#[test]
fn a_component_with_no_count_or_no_zero_lead_lists_no_bends() {
    assert_eq!(bends(&listed(&[])), None);
    let mut lead = listed(&[1183]);
    lead[3] = 1;
    assert_eq!(bends(&lead), None);
    assert_eq!(bends(&listed(&[0])), None);
}
