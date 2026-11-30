use gtk4::Align;
use gtk4::DrawingArea;
use gtk4::Label;
use gtk4::Orientation;
use gtk4::prelude::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

/// Shared change-listener list of a [`RangeSlider`].
type RangeChangeListeners = Rc<RefCell<Vec<Box<dyn Fn()>>>>;

/// A two-grip range slider for `from`/`to` style parameters. Drawn on
/// a `DrawingArea`; dragging grabs the nearest grip and the grips
/// clamp each other (no crossing). Ported from the demo's
/// `RangeSlider`, extended by `set` for config loads.
#[derive(Clone)]
pub struct RangeSlider {
    /// The `from` grip value.
    pub lower: Rc<Cell<f64>>,
    /// The `to` grip value.
    pub upper: Rc<Cell<f64>>,
    /// Change listeners run on every grip move.
    listeners: RangeChangeListeners,
    /// The drawing area - `set` needs it for `queue_draw`.
    area: DrawingArea,
    /// The slider's value bounds for `set` clamping.
    bounds: (f64, f64),
}

impl RangeSlider {
    /// Registers a change listener - the `connect_changed` pattern of
    /// the builtin widgets.
    pub fn connect_changed(&self, listener: impl Fn() + 'static) {
        self.listeners.borrow_mut().push(Box::new(listener));
    }

    /// Moves both grips programmatically (config loads) and notifies
    /// the change listeners.
    pub fn set(&self, lower: f64, upper: f64) {
        let (min, max) = self.bounds;
        self.lower.set(lower.clamp(min, max).min(upper.clamp(min, max)));
        self.upper.set(upper.clamp(min, max).max(self.lower.get()));
        self.area.queue_draw();
        for listener in self.listeners.borrow().iter() {
            listener();
        }
    }
}

/// A labeled two-grip range slider row - the grips carry `min..=max`
/// values and `marks` draws the value scale underneath.
pub fn range_slider(label: &str, min: f64, max: f64, lower: f64, upper: f64, marks: &[f64]) -> (gtk4::Box, RangeSlider) {
    let row = gtk4::Box::new(Orientation::Horizontal, 8);
    let text = Label::new(Some(label));
    text.set_halign(Align::Start);
    let area = DrawingArea::builder().hexpand(true).height_request(64).build();
    row.append(&text);
    row.append(&area);
    let marks: Rc<Vec<f64>> = Rc::new(marks.to_vec());

    const PAD: f64 = 14.0;
    let lower_cell = Rc::new(Cell::new(lower));
    let upper_cell = Rc::new(Cell::new(upper));
    let listeners: RangeChangeListeners = Rc::new(RefCell::new(Vec::new()));
    // 0 = no grip, 1 = lower, 2 = upper
    let grabbed = Rc::new(Cell::new(0_i8));

    area.set_draw_func({
        let (lower, upper) = (Rc::clone(&lower_cell), Rc::clone(&upper_cell));
        move |_, context, width, height| {
            let (w, h) = (f64::from(width), f64::from(height));
            let (track_w, mid) = (w - 2.0 * PAD, h * 0.35);
            let position = |v: f64| (v - min) / (max - min);
            let lx = PAD + track_w * position(lower.get());
            let ux = PAD + track_w * position(upper.get());
            context.set_source_rgb(0.55, 0.55, 0.55);
            context.move_to(PAD, mid);
            context.line_to(PAD + track_w, mid);
            context.set_line_width(4.0);
            let _ = context.stroke();
            context.set_source_rgb(0.2, 0.45, 0.8);
            context.move_to(lx, mid);
            context.line_to(ux, mid);
            let _ = context.stroke();
            for gx in [lx, ux] {
                context.arc(gx, mid, 8.0, 0.0, std::f64::consts::TAU);
                let _ = context.fill();
            }
            // the value scale below the track
            context.select_font_face("monospace", gtk4::cairo::FontSlant::Normal, gtk4::cairo::FontWeight::Normal);
            context.set_font_size(9.0);
            context.set_source_rgb(0.5, 0.5, 0.5);
            for &v in marks.iter() {
                let tx = PAD + track_w * position(v);
                context.move_to(tx, mid + 10.0);
                context.line_to(tx, mid + 15.0);
                context.set_line_width(1.0);
                let _ = context.stroke();
                let label = if (v - v.round()).abs() < 1e-9 { format!("{v:.0}") } else { format!("{v:.2}") };
                if let Ok(extents) = context.text_extents(&label) {
                    context.move_to(tx - extents.width() / 2.0, mid + 26.0);
                    let _ = context.show_text(&label);
                }
            }
            // the grip values above the grips - nudged apart when the
            // grips sit close together
            context.set_source_rgb(0.2, 0.45, 0.8);
            context.set_font_size(10.0);
            let close = ux - lx < 44.0;
            for (gx, value, side) in [(lx, lower.get(), -1.0_f64), (ux, upper.get(), 1.0)] {
                let label = format!("{value:.2}");
                if let Ok(extents) = context.text_extents(&label) {
                    let shift = if close { side * 14.0 } else { 0.0 };
                    context.move_to(gx - extents.width() / 2.0 + shift, mid - 13.0);
                    let _ = context.show_text(&label);
                }
            }
        }
    });

    let notify = {
        let listeners = Rc::clone(&listeners);
        let area = area.clone();
        move || {
            area.queue_draw();
            for listener in listeners.borrow().iter() {
                listener();
            }
        }
    };
    let drag = gtk4::GestureDrag::new();
    {
        let (lower, upper, grabbed) = (Rc::clone(&lower_cell), Rc::clone(&upper_cell), Rc::clone(&grabbed));
        drag.connect_drag_begin(move |drag, x, _| {
            let w = f64::from(drag.widget().map(|w| w.width()).unwrap_or(0)).max(2.0 * PAD + 1.0);
            let span = max - min;
            let lx = PAD + (w - 2.0 * PAD) * (lower.get() - min) / span;
            let ux = PAD + (w - 2.0 * PAD) * (upper.get() - min) / span;
            grabbed.set(if (x - lx).abs() <= (x - ux).abs() { 1 } else { 2 });
        });
    }
    {
        let (lower, upper, grabbed) = (Rc::clone(&lower_cell), Rc::clone(&upper_cell), Rc::clone(&grabbed));
        let notify = Rc::new(notify);
        drag.connect_drag_update(move |drag, dx, _| {
            let Some((start_x, _)) = drag.start_point() else { return };
            let w = f64::from(drag.widget().map(|w| w.width()).unwrap_or(0)).max(2.0 * PAD + 1.0);
            let value = (min + (start_x + dx - PAD) / (w - 2.0 * PAD) * (max - min)).clamp(min, max);
            match grabbed.get() {
                1 => lower.set(value.min(upper.get())),
                2 => upper.set(value.max(lower.get())),
                _ => {}
            }
            notify();
        });
    }
    {
        let grabbed = Rc::clone(&grabbed);
        drag.connect_drag_end(move |_, _, _| grabbed.set(0));
    }
    area.add_controller(drag);
    (
        row,
        RangeSlider {
            lower: lower_cell,
            upper: upper_cell,
            listeners,
            area,
            bounds: (min, max),
        },
    )
}
