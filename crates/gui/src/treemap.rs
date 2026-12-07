//! Squarified treemap layout (Bruls, Huizing, van Wijk), the same algorithm as the mockup.

/// One tile, in fractions of the treemap area (0..1 on both axes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    /// Index of the value in the input slice.
    pub ix: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Lays out `values` (sorted largest first) in a `width` x 1 rectangle and
/// returns the tiles in fractions of it. Zero values get no tile.
pub fn squarify(values: &[u64], width: f32) -> Vec<Tile> {
    let total: f64 = values.iter().map(|&v| v as f64).sum();
    let mut tiles = Vec::with_capacity(values.len());
    if total <= 0.0 {
        return tiles;
    }
    let (mut x, mut y, mut w, mut h) = (0.0f64, 0.0f64, width as f64, 1.0f64);
    let areas: Vec<(usize, f64)> = values
        .iter()
        .enumerate()
        .filter(|(_, v)| **v > 0)
        .map(|(ix, &v)| (ix, v as f64 / total * width as f64))
        .collect();
    let mut rest = &areas[..];
    while !rest.is_empty() {
        let short = w.min(h);
        let worst = |row: &[(usize, f64)]| {
            let s: f64 = row.iter().map(|(_, a)| a).sum();
            row.iter()
                .map(|(_, a)| (short * short * a / (s * s)).max(s * s / (short * short * a)))
                .fold(0.0, f64::max)
        };
        let mut n = 1;
        let mut best = worst(&rest[..1]);
        while n < rest.len() {
            let next = worst(&rest[..n + 1]);
            if next > best {
                break;
            }
            best = next;
            n += 1;
        }
        let row = &rest[..n];
        let sum: f64 = row.iter().map(|(_, a)| a).sum();
        let thick = sum / short;
        let mut offset = 0.0;
        for &(ix, a) in row {
            let len = a / thick;
            let (tx, ty, tw, th) = if w >= h {
                (x, y + offset, thick, len)
            } else {
                (x + offset, y, len, thick)
            };
            tiles.push(Tile {
                ix,
                x: (tx / width as f64) as f32,
                y: ty as f32,
                w: (tw / width as f64) as f32,
                h: th as f32,
            });
            offset += len;
        }
        if w >= h {
            x += thick;
            w -= thick;
        } else {
            y += thick;
            h -= thick;
        }
        rest = &rest[n..];
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_cover_the_area_in_proportion() {
        let values = [600, 300, 100, 0, 50];
        let tiles = squarify(&values, 1.6);
        assert_eq!(tiles.len(), 4, "a zero value gets no tile");
        let area: f32 = tiles.iter().map(|t| t.w * t.h).sum();
        assert!((area - 1.0).abs() < 1e-4);
        for t in &tiles {
            assert!(t.x >= -1e-4 && t.y >= -1e-4 && t.x + t.w <= 1.0001 && t.y + t.h <= 1.0001);
            let share = values[t.ix] as f32 / 1050.0;
            assert!((t.w * t.h - share).abs() < 1e-4);
        }
    }
}
