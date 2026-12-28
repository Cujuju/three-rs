//! Port of `three.js/examples/jsm/libs/potpack.module.js`, which is
//! [potpack](https://github.com/mapbox/potpack) by Vladimir Agafonkin.
//!
//! ISC License
//!
//! Copyright (c) 2018, Mapbox
//!
//! Permission to use, copy, modify, and/or distribute this software for any purpose
//! with or without fee is hereby granted, provided that the above copyright notice
//! and this permission notice appear in all copies.
//!
//! THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
//! REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND
//! FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
//! INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS
//! OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
//! TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
//! THIS SOFTWARE.

/// A rectangle to pack: `w` and `h` in, `x` and `y` out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PotpackBox {
    /// The width.
    pub w: f64,
    /// The height.
    pub h: f64,
    /// The left edge, written by [`potpack`].
    pub x: f64,
    /// The top edge, written by [`potpack`].
    pub y: f64,
    /// Whatever the caller tells its boxes apart by: [`potpack`] reorders
    /// them. The JS carries it as an extra property on the box object.
    pub index: usize,
}

/// What [`potpack`] returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PotpackResult {
    /// The container's width.
    pub w: f64,
    /// The container's height.
    pub h: f64,
    /// The share of the container the boxes cover, 0 for no boxes.
    pub fill: f64,
}

/// An empty rectangle of the container.
struct Space {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// Packs `boxes` into a near-square container, writing each one's `x` and `y`
/// and leaving them sorted by height, tallest first.
pub fn potpack(boxes: &mut [PotpackBox]) -> PotpackResult {
    // total box area and maximum box width
    let mut area = 0.0;
    let mut max_width = 0.0_f64;
    for b in boxes.iter() {
        area += b.w * b.h;
        max_width = max_width.max(b.w);
    }

    // sort the boxes for insertion by height, descending
    boxes.sort_by(|a, b| b.h.total_cmp(&a.h));

    // aim for a squarish resulting container, slightly adjusted for sub-100%
    // space utilization
    let start_width = (area / 0.95).sqrt().ceil().max(max_width);

    // start with a single empty space, unbounded at the bottom
    let mut spaces = vec![Space {
        x: 0.0,
        y: 0.0,
        w: start_width,
        h: f64::INFINITY,
    }];

    let mut width = 0.0_f64;
    let mut height = 0.0_f64;

    for b in boxes.iter_mut() {
        // look through spaces backwards so that we check smaller spaces first
        for i in (0..spaces.len()).rev() {
            let space = &mut spaces[i];

            // look for empty spaces that can accommodate the current box
            if b.w > space.w || b.h > space.h {
                continue;
            }

            // found the space; add the box to its top-left corner
            b.x = space.x;
            b.y = space.y;

            height = height.max(b.y + b.h);
            width = width.max(b.x + b.w);

            if b.w == space.w && b.h == space.h {
                // space matches the box exactly; remove it, the last space
                // taking its place
                spaces.swap_remove(i);
            } else if b.h == space.h {
                // space matches the box height: what is left is to the right
                space.x += b.w;
                space.w -= b.w;
            } else if b.w == space.w {
                // space matches the box width: what is left is below
                space.y += b.h;
                space.h -= b.h;
            } else {
                // otherwise the box splits the space in two: a new one to its
                // right, and this one below both
                let right = Space {
                    x: space.x + b.w,
                    y: space.y,
                    w: space.w - b.w,
                    h: b.h,
                };
                space.y += b.h;
                space.h -= b.h;
                spaces.push(right);
            }
            break;
        }
    }

    let fill = area / (width * height);
    PotpackResult {
        w: width,
        h: height,
        fill: if fill.is_nan() { 0.0 } else { fill },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(sizes: &[(f64, f64)]) -> Vec<PotpackBox> {
        sizes
            .iter()
            .enumerate()
            .map(|(index, &(w, h))| PotpackBox {
                w,
                h,
                index,
                ..PotpackBox::default()
            })
            .collect()
    }

    /// `( index, x, y )` per box, in packed order.
    fn placed(boxes: &[PotpackBox]) -> Vec<(usize, f64, f64)> {
        boxes.iter().map(|b| (b.index, b.x, b.y)).collect()
    }

    #[test]
    fn nothing_packs_into_nothing() {
        let result = potpack(&mut []);
        assert_eq!((result.w, result.h, result.fill), (0.0, 0.0, 0.0));
    }

    /// The layouts the JS module itself gives, run under node.
    #[test]
    fn layouts_match_three() {
        let p = 1.0 + 6.0 / 1024.0;

        // `webgpu_baking_shadowmap`: the ground and the model.
        let mut two = boxes(&[(p, p); 2]);
        let result = potpack(&mut two);
        assert_eq!(placed(&two), [(0, 0.0, 0.0), (1, 0.0, 1.005859375)]);
        assert_eq!((result.w, result.h), (1.005859375, 2.01171875));
        assert_eq!(result.fill, 1.0);

        let mut five = boxes(&[(p, p); 5]);
        let result = potpack(&mut five);
        assert_eq!(
            placed(&five),
            [
                (0, 0.0, 0.0),
                (1, 1.005859375, 0.0),
                (2, 0.0, 1.005859375),
                (3, 1.005859375, 1.005859375),
                (4, 0.0, 2.01171875),
            ]
        );
        assert_eq!((result.w, result.h), (2.01171875, 3.017578125));
        assert_eq!(result.fill, 0.8333333333333334);

        let mut mixed = boxes(&[
            (3.0, 2.0),
            (1.0, 5.0),
            (4.0, 4.0),
            (2.0, 2.0),
            (7.0, 1.0),
            (1.0, 1.0),
            (2.0, 5.0),
            (3.0, 3.0),
            (1.0, 4.0),
            (2.0, 1.0),
        ]);
        let result = potpack(&mut mixed);
        assert_eq!(
            placed(&mixed),
            [
                (1, 0.0, 0.0),
                (6, 1.0, 0.0),
                (2, 3.0, 0.0),
                (8, 7.0, 0.0),
                (7, 0.0, 5.0),
                (0, 3.0, 5.0),
                (3, 6.0, 5.0),
                (4, 0.0, 8.0),
                (5, 7.0, 8.0),
                (9, 3.0, 7.0),
            ]
        );
        assert_eq!((result.w, result.h), (8.0, 9.0));
        assert_eq!(result.fill, 0.8888888888888888);
    }
}
