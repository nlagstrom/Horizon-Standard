use super::*;

#[link(name = "kernel32")]
extern "system" {
    fn CompareStringEx(
        locale: *const u16,
        flags: u32,
        a: *const u16,
        a_len: i32,
        b: *const u16,
        b_len: i32,
        version: *const std::ffi::c_void,
        reserved: *const std::ffi::c_void,
        param: isize,
    ) -> i32;
}

fn by_name(a: &str, b: &str, locale: &str) -> std::cmp::Ordering {
    // NORM_IGNORECASE | SORT_DIGITSASNUMBERS, including Swedish Å, Ä and Ö.
    let order = unsafe {
        CompareStringEx(
            wide(locale).as_ptr(),
            9,
            wide(a).as_ptr(),
            -1,
            wide(b).as_ptr(),
            -1,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    };
    if order == 0 {
        a.cmp(b)
    } else {
        order.cmp(&2)
    }
}

impl Horizon {
    pub(super) fn showing_favorites(&self) -> bool {
        self.page == 1 && self.favorites && self.query.is_empty()
    }

    fn save_order(&mut self, order: &[usize], selected: usize) {
        // Keep unavailable shortcuts in place so they can return later.
        let mut pins = self.pins();
        let mut sorted = order.iter().map(|&i| self.menu[i].1.clone());
        for path in &mut pins {
            if self.menu.iter().any(|entry| &entry.1 == path) {
                *path = sorted.next().unwrap();
            }
        }
        self.save_pins(pins);
        if !self.save_failed {
            self.chosen = selected;
            self.offset = self.offset.min(selected).max(selected.saturating_sub(6));
        }
        self.dirty = true;
    }

    pub(super) fn sort_favorites(&mut self) {
        if !self.showing_favorites() {
            return;
        }
        let mut order = self.matches();
        order.sort_by(|&a, &b| by_name(&self.menu[a].0, &self.menu[b].0, tr("sv-SE", "en-US")));
        self.save_order(&order, 0);
    }

    pub(super) fn move_favorite(&mut self, from: usize, to: usize) {
        if !self.showing_favorites() {
            return;
        }
        let mut order = self.matches();
        if from == to || from >= order.len() || to >= order.len() {
            return;
        }
        let item = order.remove(from);
        order.insert(to, item);
        self.save_order(&order, to);
    }

    pub(super) fn drop_favorite(&mut self, pressed: i32, target: i32) {
        let list = self.matches();
        let Some(from) = list.iter().position(|&i| i as i32 + 2000 == pressed) else {
            return;
        };
        let Some(to) = list.iter().position(|&i| i as i32 + 2000 == target) else {
            return;
        };
        self.move_favorite(from, to);
    }
}

#[test]
fn swedish_order() {
    let mut names = ["Ö", "app 11", "Ä", "Z", "Å", "App 2"];
    names.sort_by(|a, b| by_name(a, b, "sv-SE"));
    assert_eq!(names, ["App 2", "app 11", "Z", "Å", "Ä", "Ö"]);
}
