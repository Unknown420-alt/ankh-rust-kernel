//! Minimal CSS box model layout engine

pub struct LayoutBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub padding_top: f32,
    pub padding_bottom: f32,
    pub padding_left: f32,
    pub padding_right: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
}

impl LayoutBox {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        LayoutBox {
            x,
            y,
            width: w,
            height: h,
            padding_top: 0.0,
            padding_bottom: 0.0,
            padding_left: 0.0,
            padding_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            margin_left: 0.0,
            margin_right: 0.0,
        }
    }

    pub fn content_width(&self) -> f32 {
        self.width - self.padding_left - self.padding_right
    }

    pub fn content_height(&self) -> f32 {
        self.height - self.padding_top - self.padding_bottom
    }

    pub fn content_x(&self) -> f32 {
        self.x + self.padding_left
    }

    pub fn content_y(&self) -> f32 {
        self.y + self.padding_top
    }
}

pub fn layout_block(parent: &LayoutBox, child_w: f32, child_h: f32) -> LayoutBox {
    let cx = parent.content_x();
    let cy = parent.content_y();
    LayoutBox::new(cx, cy, child_w, child_h)
}

pub fn layout_inline(
    parent: &LayoutBox,
    text_width: f32,
    text_height: f32,
    cursor_x: &mut f32,
) -> LayoutBox {
    let cx = parent.content_x() + *cursor_x;
    let cy = parent.content_y();
    *cursor_x += text_width;
    LayoutBox::new(cx, cy, text_width, text_height)
}
