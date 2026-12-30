//! Framebuffer RGBA de baja resolución y raycasting DDA (se completa en Task 7).

use crate::config::{VIEW_H, VIEW_W};
use crate::state::GameState;

pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Default for FrameBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameBuffer {
    pub fn new() -> Self {
        Self {
            width: VIEW_W,
            height: VIEW_H,
            pixels: vec![0u8; (VIEW_W * VIEW_H * 4) as usize],
        }
    }

    /// Rellena todo el framebuffer con un color RGBA opaco.
    pub fn clear(&mut self, r: u8, g: u8, b: u8) {
        for px in self.pixels.as_chunks_mut::<4>().0 {
            px[0] = r;
            px[1] = g;
            px[2] = b;
            px[3] = 255;
        }
    }

    /// Renderiza el estado actual. Placeholder hasta Task 7 (DDA completo).
    pub fn render(&mut self, _state: &GameState) {
        self.clear(0, 0, 0);
    }

    pub fn bytes(&self) -> &[u8] {
        &self.pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framebuffer_has_expected_size() {
        let fb = FrameBuffer::new();
        assert_eq!(fb.width, 320);
        assert_eq!(fb.height, 180);
        assert_eq!(fb.pixels.len(), 320 * 180 * 4);
    }

    #[test]
    fn clear_sets_rgb_and_alpha() {
        let mut fb = FrameBuffer::new();
        fb.clear(10, 20, 30);
        assert_eq!(&fb.pixels[0..4], &[10, 20, 30, 255]);
        assert_eq!(&fb.pixels[fb.pixels.len() - 4..], &[10, 20, 30, 255]);
    }
}
