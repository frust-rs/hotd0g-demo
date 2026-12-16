//! A frame clock for the parts of Yapp that animate from app state: the Hermes reply
//! streaming in (beUI's `ChatModel::advance`) and a friend's "typing…" delay.
//!
//! A frust app has no ambient tick: the shell's clock reaches a widget during `paint`
//! (`PaintCtx::frame_time`), and another frame only happens because some widget asked for
//! one. The pump is the smallest widget that closes that loop: it paints nothing,
//! republishes the frame time into a shared cell, and asks for the next frame while it is
//! active. The app reads the cell in `build`. Same shape as the pump in Frust's
//! `examples/beui-demo` (`src/pages/agents/primitives.rs`).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use frust::FrameTime;
use frust::authoring::{
    BoxConstraints, BuildCtx, ChangeFlags, LayoutCtx, PaintCtx, PaintScene, Size, View, Widget,
};

/// The longest step one [`FrameClock::tick`] reports, so a resumed app does not jump a
/// whole reply in one frame.
const MAX_STEP: Duration = Duration::from_millis(50);

/// The shell's frame clock, shared between a [pump](FrameClock::pump) in the view tree
/// and the state that reads it.
#[derive(Clone, Default)]
pub struct FrameClock {
    published: Rc<Cell<FrameTime>>,
    consumed: Option<FrameTime>,
}

impl FrameClock {
    /// Shell time since the previous tick, clamped to [`MAX_STEP`]; zero on the first
    /// tick and on any build where the pump published nothing new.
    pub fn tick(&mut self) -> Duration {
        let now = self.published.get();
        let delta = match self.consumed {
            Some(previous) => now.saturating_sub(previous),
            None => Duration::ZERO,
        };
        self.consumed = Some(now);
        delta.min(MAX_STEP)
    }

    /// A zero-sized view that keeps frames coming while `active`.
    pub fn pump(&self, active: bool) -> FramePumpView {
        FramePumpView {
            published: Rc::clone(&self.published),
            active,
        }
    }
}

/// The pump's view half.
pub struct FramePumpView {
    published: Rc<Cell<FrameTime>>,
    active: bool,
}

/// The pump's retained widget: zero-sized, paints nothing.
pub struct FramePumpWidget {
    published: Rc<Cell<FrameTime>>,
    active: bool,
}

impl<State: 'static> View<State> for FramePumpView {
    type Element = FramePumpWidget;

    fn build(&self, _ctx: &mut BuildCtx<'_>) -> FramePumpWidget {
        FramePumpWidget {
            published: Rc::clone(&self.published),
            active: self.active,
        }
    }

    fn rebuild(
        &self,
        prev: &Self,
        element: &mut FramePumpWidget,
        _ctx: &mut BuildCtx<'_>,
    ) -> ChangeFlags {
        element.published = Rc::clone(&self.published);
        if prev.active == self.active {
            return ChangeFlags::NONE;
        }
        element.active = self.active;
        // A pump just switched on needs one paint to ask for the frame after it.
        ChangeFlags::PAINT
    }
}

impl Widget for FramePumpWidget {
    fn layout(&mut self, _ctx: &mut LayoutCtx, bc: &BoxConstraints) -> Size {
        bc.constrain(Size::ZERO)
    }

    fn paint(&mut self, ctx: &mut PaintCtx, _scene: &mut dyn PaintScene) {
        if !self.active {
            return;
        }
        self.published.set(ctx.frame_time());
        ctx.request_frame();
    }
}
