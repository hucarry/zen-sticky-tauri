use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// UI 线程防抖器（基于 `slint::Timer::single_shot`）：
/// 仅在 Slint 事件循环线程中使用，支持 `trigger`、`flush`、`cancel`。
pub struct Debouncer<T: 'static> {
    delay: Duration,
    pending: Rc<RefCell<Option<T>>>,
    generation: Rc<RefCell<u64>>,
    on_fire: Rc<dyn Fn(T)>,
}

impl<T: 'static> Debouncer<T> {
    pub fn new(delay: Duration, on_fire: impl Fn(T) + 'static) -> Self {
        Self {
            delay,
            pending: Rc::new(RefCell::new(None)),
            generation: Rc::new(RefCell::new(0)),
            on_fire: Rc::new(on_fire),
        }
    }

    pub fn trigger(&self, value: T) {
        *self.pending.borrow_mut() = Some(value);
        let next_gen = {
            let mut g = self.generation.borrow_mut();
            *g = g.wrapping_add(1);
            *g
        };

        let pending = Rc::clone(&self.pending);
        let generation = Rc::clone(&self.generation);
        let on_fire = Rc::clone(&self.on_fire);
        slint::Timer::single_shot(self.delay, move || {
            if *generation.borrow() != next_gen {
                return;
            }
            if let Some(val) = pending.borrow_mut().take() {
                (on_fire)(val);
            }
        });
    }

    #[cfg(test)]
    pub fn flush(&self) {
        let mut g = self.generation.borrow_mut();
        *g = g.wrapping_add(1);
        drop(g);
        if let Some(val) = self.pending.borrow_mut().take() {
            (self.on_fire)(val);
        }
    }

    pub fn cancel(&self) {
        let mut g = self.generation.borrow_mut();
        *g = g.wrapping_add(1);
        drop(g);
        self.pending.borrow_mut().take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn debouncer_flush_and_cancel_semantics() {
        let count = Rc::new(Cell::new(0));
        let last = Rc::new(RefCell::new(String::new()));
        let c = Rc::clone(&count);
        let l = Rc::clone(&last);

        let d = Debouncer::new(Duration::from_millis(200), move |v: String| {
            c.set(c.get() + 1);
            *l.borrow_mut() = v;
        });

        // 未触发时 flush 是空操作
        d.flush();
        assert_eq!(count.get(), 0);

        // 只在有待提交数据时测试逻辑（不依赖真实事件循环定时器触发）
        *d.pending.borrow_mut() = Some("abc".to_string());
        d.flush();
        assert_eq!(count.get(), 1);
        assert_eq!(*last.borrow(), "abc");

        // cancel 丢弃待提交数据
        *d.pending.borrow_mut() = Some("ignored".to_string());
        d.cancel();
        d.flush();
        assert_eq!(count.get(), 1);
    }
}
