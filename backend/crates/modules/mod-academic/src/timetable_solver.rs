//! Places lessons into a weekly grid without teacher or class clashes.
//!
//! Greedy placement with restarts: lessons that did not fit move to the front of the next
//! attempt. Lesson hours are placed two in a row where possible and a subject is spread over
//! different days. The result is deterministic for the same input.

use std::time::{Duration, Instant};

/// Lessons of one subject for one class. Split groups taught at the same time share a load
/// with several teachers.
#[derive(Debug, Clone)]
pub struct Load {
    pub class: usize,
    pub teachers: Vec<usize>,
    /// Lesson hours still to place.
    pub hours: usize,
    /// Hours of this subject already placed, per day.
    pub placed: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Problem {
    /// Per day, per lesson: whether the next lesson follows without a break.
    pub days: Vec<Vec<bool>>,
    /// `[class][day]` bit mask of taken lessons.
    pub class_busy: Vec<Vec<u64>>,
    /// `[teacher][day]` bit mask of taken lessons.
    pub teacher_busy: Vec<Vec<u64>>,
    pub loads: Vec<Load>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub load: usize,
    pub day: usize,
    pub lesson: usize,
}

#[derive(Debug, Default, Clone)]
pub struct Solution {
    pub placements: Vec<Placement>,
    /// Hours that did not fit, per load.
    pub unplaced: Vec<usize>,
}

const MAX_ATTEMPTS: u32 = 400;
/// Attempts kept after everything fits, to pick the tidiest result.
const POLISH_ATTEMPTS: u32 = 12;

struct Rng(u64);

impl Rng {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }
}

pub fn solve(problem: &Problem, budget: Duration) -> Solution {
    let started = Instant::now();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut urgency = vec![0u64; problem.loads.len()];
    let mut best: Option<(usize, u64, Solution)> = None;
    let mut complete = 0;
    for attempt in 0..MAX_ATTEMPTS {
        if attempt > 0 && started.elapsed() > budget {
            break;
        }
        let (cost, solution) = place_all(problem, &urgency, &mut rng);
        let missing: usize = solution.unplaced.iter().sum();
        for (load, hours) in solution.unplaced.iter().enumerate() {
            urgency[load] += *hours as u64;
        }
        if best
            .as_ref()
            .is_none_or(|(m, c, _)| (missing, cost) < (*m, *c))
        {
            best = Some((missing, cost, solution));
        }
        if missing == 0 {
            complete += 1;
            if complete >= POLISH_ATTEMPTS {
                break;
            }
        }
    }
    best.map(|(_, _, solution)| solution).unwrap_or_default()
}

fn place_all(problem: &Problem, urgency: &[u64], rng: &mut Rng) -> (u64, Solution) {
    let mut class_busy = problem.class_busy.clone();
    let mut teacher_busy = problem.teacher_busy.clone();
    let mut on_day: Vec<Vec<u8>> = problem.loads.iter().map(|l| l.placed.clone()).collect();
    let mut teacher_hours = vec![0u64; teacher_busy.len()];
    for load in &problem.loads {
        for &teacher in &load.teachers {
            teacher_hours[teacher] += load.hours as u64;
        }
    }

    let mut blocks: Vec<(u64, usize, usize)> = Vec::new();
    for (index, load) in problem.loads.iter().enumerate() {
        let busiest = load
            .teachers
            .iter()
            .map(|&t| teacher_hours[t])
            .max()
            .unwrap_or(0);
        let mut left = load.hours;
        while left > 0 {
            let size = left.min(2);
            left -= size;
            let rank = urgency[index] * 40 + busiest * 4 + size as u64 * 12 + rng.below(16);
            blocks.push((rank, index, size));
        }
    }
    blocks.sort_by(|a, b| b.cmp(a));

    let mut cost = 0;
    let mut solution = Solution {
        placements: Vec::new(),
        unplaced: vec![0; problem.loads.len()],
    };
    for (_, index, size) in blocks {
        let load = &problem.loads[index];
        let mut parts = vec![size];
        while let Some(part) = parts.pop() {
            // The last lesson never has a joined successor, so a pair stays inside the day.
            let mut choice: Option<(u64, usize, usize)> = None;
            for (day, lessons) in problem.days.iter().enumerate() {
                let busy = load
                    .teachers
                    .iter()
                    .fold(class_busy[load.class][day], |mask, &t| {
                        mask | teacher_busy[t][day]
                    });
                let need: u64 = (1 << part) - 1;
                for (start, joined) in lessons.iter().enumerate() {
                    if busy & (need << start) != 0 || (part == 2 && !joined) {
                        continue;
                    }
                    let repeat = u64::from(on_day[index][day]) * 60;
                    let score = start as u64 * 8 + repeat + rng.below(6);
                    if choice.is_none_or(|(s, _, _)| score < s) {
                        choice = Some((score, day, start));
                    }
                }
            }
            match choice {
                Some((score, day, start)) => {
                    cost += score;
                    let mask = ((1u64 << part) - 1) << start;
                    class_busy[load.class][day] |= mask;
                    for &teacher in &load.teachers {
                        teacher_busy[teacher][day] |= mask;
                    }
                    on_day[index][day] += part as u8;
                    solution
                        .placements
                        .extend((start..start + part).map(|lesson| Placement {
                            load: index,
                            day,
                            lesson,
                        }));
                }
                None if part == 2 => parts.extend([1, 1]),
                None => solution.unplaced[index] += part,
            }
        }
    }
    (cost, solution)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUDGET: Duration = Duration::from_secs(5);

    fn grid(days: usize, lessons: usize) -> Vec<Vec<bool>> {
        (0..days)
            .map(|_| (0..lessons).map(|i| i + 1 < lessons).collect())
            .collect()
    }

    fn problem(
        days: usize,
        lessons: usize,
        classes: usize,
        teachers: usize,
        loads: Vec<(usize, Vec<usize>, usize)>,
    ) -> Problem {
        Problem {
            days: grid(days, lessons),
            class_busy: vec![vec![0; days]; classes],
            teacher_busy: vec![vec![0; days]; teachers],
            loads: loads
                .into_iter()
                .map(|(class, teachers, hours)| Load {
                    class,
                    teachers,
                    hours,
                    placed: vec![0; days],
                })
                .collect(),
        }
    }

    fn assert_no_clash(problem: &Problem, solution: &Solution) {
        let mut class_busy = problem.class_busy.clone();
        let mut teacher_busy = problem.teacher_busy.clone();
        for p in &solution.placements {
            let load = &problem.loads[p.load];
            let bit = 1u64 << p.lesson;
            assert!(p.lesson < problem.days[p.day].len());
            assert_eq!(class_busy[load.class][p.day] & bit, 0, "class clash {p:?}");
            class_busy[load.class][p.day] |= bit;
            for &t in &load.teachers {
                assert_eq!(teacher_busy[t][p.day] & bit, 0, "teacher clash {p:?}");
                teacher_busy[t][p.day] |= bit;
            }
        }
    }

    #[test]
    fn fills_a_whole_school() {
        // 18 classes, 40 of 42 lesson hours each, teachers with up to 24 hours.
        let subjects = [4, 4, 4, 4, 4, 4, 4, 4, 4, 4];
        let mut loads = Vec::new();
        for class in 0..18 {
            for (subject, hours) in subjects.iter().enumerate() {
                loads.push((class, vec![subject * 3 + class / 6], *hours));
            }
        }
        let p = problem(6, 7, 18, 30, loads);
        let solution = solve(&p, BUDGET);
        assert_no_clash(&p, &solution);
        assert_eq!(solution.unplaced.iter().sum::<usize>(), 0);
        assert_eq!(solution.placements.len(), 18 * 40);
    }

    #[test]
    fn keeps_taken_lessons_and_absent_days() {
        let mut p = problem(5, 4, 1, 1, vec![(0, vec![0], 4)]);
        // The teacher only comes on days 2 and 4, and the class is taken in the first lesson.
        for day in [0, 2, 4] {
            p.teacher_busy[0][day] = u64::MAX;
        }
        p.class_busy[0] = vec![1; 5];
        let solution = solve(&p, BUDGET);
        assert_no_clash(&p, &solution);
        assert_eq!(solution.unplaced, [0]);
        assert!(
            solution
                .placements
                .iter()
                .all(|x| [1, 3].contains(&x.day) && x.lesson > 0)
        );
    }

    #[test]
    fn spreads_a_subject_and_pairs_lessons() {
        let p = problem(5, 8, 1, 1, vec![(0, vec![0], 4)]);
        let solution = solve(&p, BUDGET);
        let mut per_day = [0; 5];
        for x in &solution.placements {
            per_day[x.day] += 1;
        }
        per_day.sort_unstable();
        assert_eq!(per_day, [0, 0, 0, 2, 2]);
    }

    #[test]
    fn pairs_never_span_a_break() {
        let mut p = problem(1, 4, 1, 1, vec![(0, vec![0], 2)]);
        p.days[0] = vec![false, true, false, false];
        let solution = solve(&p, BUDGET);
        let lessons: Vec<_> = solution.placements.iter().map(|x| x.lesson).collect();
        assert_eq!(lessons, [1, 2]);
    }

    #[test]
    fn reports_hours_that_do_not_fit() {
        let p = problem(1, 3, 2, 1, vec![(0, vec![0], 2), (1, vec![0], 2)]);
        let solution = solve(&p, BUDGET);
        assert_no_clash(&p, &solution);
        assert_eq!(solution.unplaced.iter().sum::<usize>(), 1);
    }

    #[test]
    fn split_groups_share_the_lesson() {
        let p = problem(2, 2, 1, 2, vec![(0, vec![0, 1], 4)]);
        let solution = solve(&p, BUDGET);
        assert_no_clash(&p, &solution);
        assert_eq!(solution.placements.len(), 4);
    }
}
