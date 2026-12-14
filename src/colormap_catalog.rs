//! Lazy decoding of the rio-tiler 9.4.14 palettes. See PROVENANCE.md and NOTICE.

use crate::{ColormapLut, ColormapName, name::TABLES};
use std::sync::OnceLock;

const CATALOG_LEN: usize = ColormapName::CATALOG.len();

pub(crate) struct Table {
    pub(crate) data: &'static [u8],
    pub(crate) slot: u8,
    pub(crate) base: u8,
    pub(crate) reverse: bool,
    pub(crate) start: u16,
    pub(crate) end: u16,
}

impl Table {
    fn decode(&self) -> ColormapLut {
        // Opaque RGB, three planes of wrapping deltas. Decode directly into
        // the requested orientation without initializing the other LUT.
        let mut rgb = [[0; 3]; 256];
        let offset = usize::from(self.base) * 768;
        for (channel, plane) in self.data[offset..offset + 768]
            .as_chunks::<256>()
            .0
            .iter()
            .enumerate()
        {
            let mut value = 0u8;
            for (i, &delta) in plane.iter().enumerate() {
                value = value.wrapping_add(delta);
                rgb[if self.reverse { 255 - i } else { i }][channel] = value;
            }
        }

        // Upstream sampled some reversed ramps independently. Each correction
        // skips 0..63 RGB bytes, then adds/subtracts one or supplies a literal.
        let mut corrections = self.data[self.start as usize..self.end as usize].iter();
        let mut pos = 0;
        let bytes = rgb.as_flattened_mut();
        while let Some(&code) = corrections.next() {
            pos += usize::from(code >> 2);
            match code & 3 {
                0 => continue,
                1 => bytes[pos] += 1,
                2 => bytes[pos] -= 1,
                _ => bytes[pos] = *corrections.next().expect("missing literal"),
            }
            pos += 1;
        }
        ColormapLut::from_rgb(&rgb)
    }
}

static SLOTS: [OnceLock<Box<ColormapLut>>; CATALOG_LEN] = [const { OnceLock::new() }; CATALOG_LEN];

#[inline]
pub(crate) fn catalog_lut(index: usize) -> &'static ColormapLut {
    let table = &TABLES[index];
    SLOTS[usize::from(table.slot)].get_or_init(|| Box::new(table.decode()))
}

#[cfg(all(test, feature = "catalog"))]
mod tests;
