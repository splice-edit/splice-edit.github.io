// Lucide 1.94.0. Order matches the 20 x 20 four-bit coverage masks in lucide.bin.
#[derive(Clone, Copy)]
#[repr(usize)]
pub enum Icon {
    FolderOpen,
    Settings,
    Undo2,
    Redo2,
    Upload,
    Plus,
    Minus,
    ChevronLeft,
    ChevronRight,
    RotateCcw,
    RotateCw,
    ArrowsFromAxisVertical,
    ArrowsFromAxisHorizontal,
    ArrowLeft,
    ArrowRight,
    X,
    Play,
    Pause,
    Square,
    StepBack,
    StepForward,
    Volume2,
    VolumeX,
    Maximize,
    Minimize,
    Info,
    Crop,
    Scissors,
    Scaling,
    RefreshCw,
    SquareCheck,
    Trash,
    Focus,
    ZoomIn,
    ZoomOut,
    Film,
    RotateCcwSquare,
}
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;
const MASKS: &[u8] = include_bytes!("lucide.bin");
const SIDE: i32 = 20;
pub struct Atlas {
    colors: [u32; 4],
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}
impl Atlas {
    pub fn new(target: HDC, colors: [u32; 4]) -> Self {
        // One premultiplied alpha sprite sheet for all toolbar colors, created once per surface.
        unsafe {
            let dc = CreateCompatibleDC(target);
            let mut info = BITMAPINFO::default();
            let width = SIDE * colors.len() as i32;
            let height = (MASKS.len() / 200) as i32 * SIDE;
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut data = null_mut();
            let bitmap = CreateDIBSection(target, &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
            if !data.is_null() {
                let sheet =
                    std::slice::from_raw_parts_mut(data.cast::<u32>(), (width * height) as usize);
                for (i, px) in sheet.iter_mut().enumerate() {
                    let x = i % width as usize;
                    let n = i / width as usize * 20 + x % 20;
                    let alpha = ((MASKS[n / 2] >> ((n % 2) * 4)) & 15) as u32 * 17;
                    let color = colors[x / 20];
                    let premul = |shift: u32| (((color >> shift) & 255) * alpha / 255) << shift;
                    *px = alpha << 24 | premul(16) | premul(8) | premul(0);
                }
            }
            let previous = SelectObject(dc, bitmap);
            Self {
                dc,
                colors,
                bitmap,
                previous,
            }
        }
    }
    pub fn dim(&self, target: HDC, x: i32, y: i32, w: i32, h: i32) {
        // The unused corner pixel is transparent black. Ignore its alpha for a uniform shade.
        unsafe {
            GdiAlphaBlend(
                target,
                x,
                y,
                w,
                h,
                self.dc,
                0,
                0,
                1,
                1,
                BLENDFUNCTION {
                    BlendOp: 0,
                    BlendFlags: 0,
                    SourceConstantAlpha: 154,
                    AlphaFormat: 0,
                },
            );
        }
    }
    pub fn draw(&self, target: HDC, icon: Icon, x: i32, y: i32, color: u32) {
        let column = self.colors.iter().position(|c| *c == color).unwrap_or(0) as i32;
        unsafe {
            GdiAlphaBlend(
                target,
                x,
                y,
                SIDE,
                SIDE,
                self.dc,
                column * SIDE,
                icon as i32 * SIDE,
                SIDE,
                SIDE,
                BLENDFUNCTION {
                    BlendOp: 0,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: 1,
                },
            );
        }
    }
}
impl Drop for Atlas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
        }
    }
}
