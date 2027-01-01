use crate::physics::aabb::Aabb;

use super::world_graph::{CheckpointState, TransitionGate};

const WALK_OUT_DUR: f32 = 0.30;
const LOADING_DUR: f32 = 0.35;
const FADE_IN_DUR: f32 = 0.32;
const GRACE_IMMUNITY: f32 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SwapTarget {
    Gate {
        room_id: &'static str,
        spawn_id: &'static str,
        walk_in_dir: i8,
    },
    Checkpoint(CheckpointState),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransitionState {
    None,
    WalkOutAndFadeOut {
        timer: f32,
        duration: f32,
        walk_dir: i8,
        target_room: &'static str,
        target_spawn: &'static str,
    },
    LoadingSwap {
        timer: f32,
        duration: f32,
        swapped: bool,
        target: SwapTarget,
    },
    FadeInAndWalkIn {
        timer: f32,
        duration: f32,
        walk_dir: i8,
    },
}

#[derive(Debug, Clone)]
pub struct TransitionController {
    pub state: TransitionState,
    pub gate_grace_timer: f32,
}

impl TransitionController {
    pub fn new() -> Self {
        Self {
            state: TransitionState::None,
            gate_grace_timer: 0.45,
        }
    }

    pub fn reset(&mut self) {
        self.state = TransitionState::None;
        self.gate_grace_timer = 0.45;
    }

    pub fn is_active(&self) -> bool {
        !matches!(self.state, TransitionState::None)
    }

    pub fn fade_alpha(&self) -> f32 {
        match self.state {
            TransitionState::None => 0.0,
            TransitionState::WalkOutAndFadeOut { timer, duration, .. } => {
                let t = (timer / duration.max(0.001)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            }
            TransitionState::LoadingSwap { .. } => 1.0,
            TransitionState::FadeInAndWalkIn { timer, duration, .. } => {
                let t = (1.0 - timer / duration.max(0.001)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            }
        }
    }

    pub fn show_loading_icon(&self) -> f32 {
        match self.state {
            TransitionState::LoadingSwap { timer, duration, .. } => {
                let t = (timer / duration.max(0.001)).clamp(0.0, 1.0);
                let fade_in = (t * 5.0).min(1.0);
                let fade_out = ((1.0 - t) * 5.0).min(1.0);
                fade_in.min(fade_out)
            }
            _ => 0.0,
        }
    }

    pub fn auto_walk_dir(&self) -> Option<i8> {
        match self.state {
            TransitionState::WalkOutAndFadeOut { walk_dir, .. } => Some(walk_dir),
            TransitionState::FadeInAndWalkIn { walk_dir, .. } if walk_dir != 0 => Some(walk_dir),
            _ => None,
        }
    }

    pub fn try_trigger(&mut self, player_aabb: &Aabb, gates: &[TransitionGate]) -> bool {
        if self.is_active() || self.gate_grace_timer > 0.0 {
            return false;
        }
        for gate in gates {
            if player_aabb.overlaps(&gate.trigger) {
                self.state = TransitionState::WalkOutAndFadeOut {
                    timer: 0.0,
                    duration: WALK_OUT_DUR,
                    walk_dir: gate.walk_dir,
                    target_room: gate.target_room,
                    target_spawn: gate.target_spawn,
                };
                return true;
            }
        }
        false
    }

    /// Triggers an immediate black-curtain room swap back to the active checkpoint (Bench or initial spawn).
    pub fn trigger_checkpoint_respawn(&mut self, checkpoint: CheckpointState) {
        self.state = TransitionState::LoadingSwap {
            timer: 0.0,
            duration: LOADING_DUR,
            swapped: false,
            target: SwapTarget::Checkpoint(checkpoint),
        };
    }

    /// Steps the transition state machine. Returns `Some(SwapTarget)` exactly once
    /// during `LoadingSwap` when the screen is fully black so room buffers can be swapped seamlessly.
    pub fn step(&mut self, dt: f32) -> (Option<SwapTarget>, bool) {
        if !dt.is_finite() || dt <= 0.0 {
            return (None, false);
        }
        let h = dt.clamp(0.0, 0.05);
        self.gate_grace_timer = (self.gate_grace_timer - h).max(0.0);

        let mut swap_req = None;
        let mut entered_fade_in = false;

        match self.state {
            TransitionState::None => {}
            TransitionState::WalkOutAndFadeOut {
                ref mut timer,
                duration,
                walk_dir,
                target_room,
                target_spawn,
            } => {
                *timer += h;
                if *timer >= duration {
                    self.state = TransitionState::LoadingSwap {
                        timer: 0.0,
                        duration: LOADING_DUR,
                        swapped: false,
                        target: SwapTarget::Gate {
                            room_id: target_room,
                            spawn_id: target_spawn,
                            walk_in_dir: walk_dir,
                        },
                    };
                }
            }
            TransitionState::LoadingSwap {
                ref mut timer,
                duration,
                ref mut swapped,
                target,
            } => {
                if !*swapped {
                    *swapped = true;
                    swap_req = Some(target);
                }
                *timer += h;
                if *timer >= duration {
                    self.gate_grace_timer = GRACE_IMMUNITY;
                    let walk_in_dir = match target {
                        SwapTarget::Gate { walk_in_dir, .. } => walk_in_dir,
                        SwapTarget::Checkpoint(_) => 0,
                    };
                    self.state = TransitionState::FadeInAndWalkIn {
                        timer: 0.0,
                        duration: FADE_IN_DUR,
                        walk_dir: walk_in_dir,
                    };
                    entered_fade_in = true;
                }
            }
            TransitionState::FadeInAndWalkIn {
                ref mut timer,
                duration,
                ..
            } => {
                *timer += h;
                if *timer >= duration {
                    self.state = TransitionState::None;
                }
            }
        }

        (swap_req, entered_fade_in)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::world_graph::GateEdge;

    #[test]
    fn transition_controller_cycles_and_enforces_gate_grace_immunity() {
        let mut tc = TransitionController::new();
        tc.gate_grace_timer = 0.0;
        let gate = TransitionGate {
            edge: GateEdge::Right,
            trigger: Aabb::new(1460.0, 560.0, 60.0, 160.0),
            target_room: "sunlit_crossing",
            target_spawn: "from_left",
            walk_dir: 1,
        };
        let player = Aabb::new(1470.0, 676.0, 24.0, 44.0);
        assert!(tc.try_trigger(&player, &[gate.clone()]));
        assert!(tc.is_active());

        let mut swaps = 0;
        let mut fade_ins = 0;
        for _ in 0..150 {
            let (s, fi) = tc.step(1.0 / 120.0);
            if let Some(target) = s {
                assert!(matches!(
                    target,
                    SwapTarget::Gate {
                        room_id: "sunlit_crossing",
                        spawn_id: "from_left",
                        walk_in_dir: 1,
                    }
                ));
                swaps += 1;
            }
            if fi {
                fade_ins += 1;
            }
            if swaps == 1 && fade_ins == 1 && !tc.is_active() {
                break;
            }
        }
        assert_eq!(swaps, 1, "expected exactly 1 room swap");
        assert_eq!(fade_ins, 1, "expected exactly 1 fade-in event");
        assert!(!tc.is_active());
        assert!(tc.gate_grace_timer > 0.1, "grace timer must protect against immediate re-trigger");
        assert!(!tc.try_trigger(&player, &[gate]), "gate must stay suppressed during grace immunity");
    }
}
