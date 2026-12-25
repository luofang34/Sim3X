//! Cuts the scenes of a sheet into triangles, no more of them than the renderer takes.

use sim_glass::{Faces, Keep, SceneSlot};
use sim_indicate::{GlyphCache, PlacedScene, tessellate_placed_scenes_into};
use sim_render::VectorVertex;

use crate::GlassViewError;

#[cfg(test)]
mod tests;

/// Cuts scenes into triangles.
pub(crate) struct Cutter {
    faces: Faces,
    letters: GlyphCache,
    vertices: Vec<VectorVertex>,
    /// It was said that something is left out. It would be said with every frame otherwise.
    told: bool,
}

/// The size of the screen that scenes are placed on, in their own units and in physical
/// pixels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Screen {
    pub(crate) design: [f32; 2],
    pub(crate) physical: [u32; 2],
}

impl Cutter {
    pub(crate) fn new(faces: Faces) -> Self {
        Self {
            faces,
            letters: GlyphCache::default(),
            vertices: Vec::new(),
            told: false,
        }
    }

    /// Cuts `scenes` into triangles of at most `most` bytes. When all of them are more, the
    /// scenes go that may, the least important first. If those that never go are too much by
    /// themselves, all of them are given, for the renderer to refuse: a picture that lacks a
    /// warning must not look like one without a warning.
    pub(crate) fn cut_within(
        &mut self,
        scenes: &[SceneSlot],
        screen: Screen,
        most: u64,
    ) -> Result<&[VectorVertex], GlassViewError> {
        self.cut(scenes, screen)?;
        let all = self.bytes();
        if all <= most {
            return Ok(&self.vertices);
        }
        let mut sizes = Vec::with_capacity(scenes.len());
        for slot in scenes {
            self.cut([slot], screen)?;
            sizes.push((slot.keep, self.bytes()));
        }
        let stays = staying(&sizes, most);
        let kept = scenes.iter().zip(&stays);
        self.cut(
            kept.filter_map(|(slot, stays)| stays.then_some(slot)),
            screen,
        )?;
        if !std::mem::replace(&mut self.told, true) {
            let left_out = stays.iter().filter(|stays| !**stays).count();
            tracing::warn!(
                bytes = all,
                most,
                scenes = scenes.len(),
                left_out,
                "a sheet is more than the renderer takes; what matters least is left out"
            );
        }
        Ok(&self.vertices)
    }

    fn bytes(&self) -> u64 {
        std::mem::size_of_val(self.vertices.as_slice()) as u64
    }

    fn cut<'a>(
        &mut self,
        scenes: impl IntoIterator<Item = &'a SceneSlot>,
        screen: Screen,
    ) -> Result<(), GlassViewError> {
        let scenes = scenes.into_iter().map(|slot| PlacedScene {
            scene: &slot.scene,
            rect: [slot.rect.x, slot.rect.y, slot.rect.w, slot.rect.h],
        });
        tessellate_placed_scenes_into(
            scenes,
            screen.design,
            screen.physical,
            (&self.faces.table(), &mut self.letters),
            &mut self.vertices,
        )
        .map_err(GlassViewError::Scene)
    }
}

/// Which of the scenes of these sizes stay, so that they are `most` bytes together: those
/// that matter least go first, and of those that matter alike the ones drawn first, which lie
/// beneath the others.
fn staying(sizes: &[(Keep, u64)], most: u64) -> Vec<bool> {
    let mut together: u64 = sizes.iter().map(|(_, bytes)| bytes).sum();
    let mut stays = vec![true; sizes.len()];
    let mut order: Vec<_> = sizes.iter().zip(&mut stays).collect();
    order.sort_by_key(|((keep, _), _)| *keep);
    for ((keep, bytes), stays) in order {
        if together <= most || *keep == Keep::Always {
            break;
        }
        together -= bytes;
        *stays = false;
    }
    stays
}
