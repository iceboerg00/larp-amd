use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;

use super::View;

impl View {
    /// Ignore unused words before the view is interned, including when its
    /// address cannot be packed and the whole view becomes a table key.
    pub(crate) fn placed(unordered: bool, resource: [u32; 14], mut desc: [u32; 16]) -> Self {
        static NORMAL: OnceLock<bool> = OnceLock::new();
        if *NORMAL
            .get_or_init(|| !std::env::var("LARP_PLACED_NORMAL").is_ok_and(|v| v.trim() == "0"))
        {
            clear_view_padding(unordered, &mut desc);
            Self::Placed(unordered, crate::resource::placed_desc_key(&resource), desc)
        } else {
            Self::Placed(unordered, resource, desc)
        }
    }
}

fn clear_view_padding(unordered: bool, desc: &mut [u32; 16]) {
    // End of the active D3D12 union member in 32-bit words from the start
    // of the descriptor. The buffer structs themselves have tail padding.
    let end = if unordered {
        match D3D12_UAV_DIMENSION(desc[1] as i32) {
            D3D12_UAV_DIMENSION_BUFFER => 9,
            D3D12_UAV_DIMENSION_TEXTURE1D | D3D12_UAV_DIMENSION_TEXTURE2DMS => 3,
            D3D12_UAV_DIMENSION_TEXTURE1DARRAY | D3D12_UAV_DIMENSION_TEXTURE3D => 5,
            D3D12_UAV_DIMENSION_TEXTURE2D | D3D12_UAV_DIMENSION_TEXTURE2DMSARRAY => 4,
            D3D12_UAV_DIMENSION_TEXTURE2DARRAY => 6,
            _ => 10,
        }
    } else {
        desc[3] = 0; // Alignment gap between the component mapping and the union.
        match D3D12_SRV_DIMENSION(desc[1] as i32) {
            D3D12_SRV_DIMENSION_BUFFER
            | D3D12_SRV_DIMENSION_TEXTURE1DARRAY
            | D3D12_SRV_DIMENSION_TEXTURECUBEARRAY => 9,
            D3D12_SRV_DIMENSION_TEXTURE1D
            | D3D12_SRV_DIMENSION_TEXTURE3D
            | D3D12_SRV_DIMENSION_TEXTURECUBE => 7,
            D3D12_SRV_DIMENSION_TEXTURE2D => 8,
            D3D12_SRV_DIMENSION_TEXTURE2DMS => 5,
            D3D12_SRV_DIMENSION_TEXTURE2DMSARRAY
            | D3D12_SRV_DIMENSION_RAYTRACING_ACCELERATION_STRUCTURE => 6,
            _ => 10, // Includes Texture2DArray, which uses the entire union.
        }
    };
    // Words 10..16 carry the placed address (or mip handle) and console fields.
    desc[end..10].fill(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::descriptor::{view_at, words_for};
    use std::collections::BTreeSet;

    #[test]
    fn padding_variants_share_a_record_on_each_address_path() {
        let raw = std::env::var("LARP_PLACED_NORMAL").is_ok_and(|v| v.trim() == "0");
        for address in [0x1234_5678u64, crate::mips::HANDLE | 0x0100_1234, 1 << 44] {
            let mut resource = [0; 14];
            resource[0] = 3; // Texture2D
            let mut desc = [0; 16];
            desc[1] = D3D12_SRV_DIMENSION_TEXTURE2D.0 as u32;
            desc[5] = 4;
            desc[10] = address as u32;
            desc[11] = (address >> 32) as u32;
            desc[12..].copy_from_slice(&[11, 12, 13, 14]);
            let clean = View::Placed(false, resource, desc);
            let mut records = BTreeSet::new();
            for noise in 0..4096 {
                resource[1] = noise;
                resource[13] = noise;
                desc[3] = noise;
                desc[8..10].fill(noise);
                let expected = if raw {
                    View::Placed(false, resource, desc)
                } else {
                    clean.clone()
                };
                let words = words_for(View::placed(false, resource, desc));
                assert_eq!(view_at(words[0], words[1]), Some(expected));
                records.insert(words);
            }
            assert_eq!(records.len(), if raw { 4096 } else { 1 });
        }
    }

    #[test]
    fn live_fields_survive_for_both_union_layouts() {
        // The last Texture1DArray SRV field is ResourceMinLODClamp. In a
        // buffer UAV, word 3 is part of FirstElement, and word 8 is Flags.
        for (unordered, dimension, last_used) in [
            (false, D3D12_SRV_DIMENSION_TEXTURE1DARRAY.0, 8),
            (false, D3D12_SRV_DIMENSION_TEXTURE2DARRAY.0, 9),
            (true, D3D12_UAV_DIMENSION_BUFFER.0, 8),
            (true, D3D12_UAV_DIMENSION_TEXTURE2DARRAY.0, 5),
            (false, 99, 9),
            (true, 99, 9),
        ] {
            let mut desc = std::array::from_fn(|i| i as u32 + 1);
            desc[1] = dimension as u32;
            let original = desc;
            clear_view_padding(unordered, &mut desc);
            for (i, &word) in desc.iter().enumerate() {
                let padding = (!unordered && i == 3) || (i > last_used && i < 10);
                assert_eq!(
                    word,
                    if padding { 0 } else { original[i] },
                    "word {i} of {original:?}"
                );
            }
        }
    }
}
