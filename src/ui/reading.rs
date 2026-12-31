use super::*;

impl Reader {
    fn visit(&self) -> Visit {
        Visit {
            place: self.regular.unwrap_or(self.state.place),
            daily: self.state.daily.clone(),
        }
    }
    pub(super) fn remember(&mut self) {
        let here = self.visit();
        if self.state.back.last() != Some(&here) {
            self.state.back.push(here);
            if self.state.back.len() > 50 {
                self.state.back.remove(0);
            }
        }
        self.state.forward.clear();
    }
    pub(super) fn navigate(&mut self, forward: bool) {
        let here = self.visit();
        let (from, to) = if forward {
            (&mut self.state.forward, &mut self.state.back)
        } else {
            (&mut self.state.back, &mut self.state.forward)
        };
        if let Some(visit) = from.pop() {
            to.push(here);
            self.regular = None;
            self.highlight.clear();
            self.state.daily = visit.daily.filter(|d| {
                d.month == hijri(self.state.options.offset).1
                    && daily_count(d.day, visit.place).is_some()
            });
            // Restore the view without advancing or completing a plan.
            self.display(visit.place);
        }
    }

    pub(super) fn undo(&mut self, day: usize, month: String) {
        if !self
            .state
            .progress
            .months
            .get_mut(&month)
            .is_some_and(|set| set.remove(&day))
        {
            return;
        }
        let last = PORTIONS[day - 1][1];
        let p = (last, COUNTS[last - 1] - 1);
        self.state.positions.insert(day, (month.clone(), p));
        self.regular = None;
        self.state.daily = Some(Daily {
            day,
            month,
            repeated: false,
        });
        self.display(p);
        self.hits.clear();
    }

    // Build a suffix sum only for the current portion. Redrawing stays O(1).
    pub(super) fn minutes(&mut self, day: usize, position: usize) -> usize {
        if self.word_counts.0 != day {
            let [first, last] = PORTIONS[day - 1];
            let words = &mut self.word_counts.1;
            words.clear();
            let mut total = 0;
            for s in (first..=last).rev().chain([1]) {
                for a in (1..=COUNTS[s - 1]).rev() {
                    total += verse((s, a), 0).split_whitespace().count();
                    words.push(total);
                }
            }
            self.word_counts.0 = day;
        }
        let words = &self.word_counts.1;
        words[words.len() - position].div_ceil(self.state.pace())
    }
}
