/-
  SPDX-FileCopyrightText: 2026 Sebastien Rousseau
  SPDX-License-Identifier: MIT OR Apache-2.0

  How much of the processor drawing may take: `app/src/budget.rs`. Times are whole nanoseconds.
-/
namespace BeonuxTerminalProofs.Budget

/-- One part in this many, `PARTS`. -/
abbrev parts : Nat := 34

/-- `DEAREST`: a picture that took longer is paid for as if it took so long. -/
abbrev dearest : Nat := 20000000

/-- What is paid for a picture. -/
def charge (cost : Nat) : Nat := min cost dearest

/-- `pay`: when the next picture is free, after one that ended at `now`. -/
def pay (free now cost : Nat) : Nat := max free now + charge cost * (parts - 1)

/-- When the next picture is free after all of these, each with its time and its cost. -/
def payAll (free : Nat) : List (Nat × Nat) → Nat
  | [] => free
  | (now, cost) :: rest => payAll (pay free now cost) rest

/-- What all of these have paid. -/
def charged : List (Nat × Nat) → Nat
  | [] => 0
  | (_, cost) :: rest => charge cost + charged rest

/-- Every payment moves the next free moment by 33 times its cost. None is forgotten. -/
theorem all_is_paid (pictures : List (Nat × Nat)) (start : Nat) :
    start + (parts - 1) * charged pictures ≤ payAll start pictures := by
  induction pictures generalizing start with
  | nil => simp [charged, payAll]
  | cons picture rest ih =>
    obtain ⟨now, cost⟩ := picture
    have h := ih (pay start now cost)
    simp only [charged, payAll, pay, parts] at h ⊢
    omega

/-- Whenever nothing is owed, drawing has had less than 5 percent of the time since the start. A
picture that was held up by something else counts with `dearest`. -/
theorem less_than_five_percent (pictures : List (Nat × Nat)) (start now : Nat)
    (later : start < now) (free : payAll start pictures ≤ now) :
    100 * charged pictures < 5 * (now - start) := by
  have h := all_is_paid pictures start
  simp only [parts] at h
  omega

/-- `wait`, for a view whose last picture was made at `last`. -/
def wait (free last patience now : Nat) : Nat := min free (last + patience) - now

/-- Nobody waits longer than their patience, however much is owed. -/
theorem never_longer_than_patience (free last patience now : Nat) (past : last ≤ now) :
    wait free last patience now ≤ patience := by
  simp only [wait]
  omega

/-- `next_beat`: the moment after `last` at which all windows that nobody uses draw. -/
def nextBeat (began last beat : Nat) : Nat := began + beat * ((last - began) / beat + 1)

/-- It comes after the last picture, and no later than the patience after it. -/
theorem beat_is_within_patience (began last beat : Nat) (after : began ≤ last) (some : 0 < beat) :
    last < nextBeat began last beat ∧ nextBeat began last beat ≤ last + beat := by
  have whole := Nat.div_add_mod (last - began) beat
  have rest := Nat.mod_lt (last - began) some
  simp only [nextBeat, Nat.mul_add, Nat.mul_one]
  generalize beat * ((last - began) / beat) = many at whole ⊢
  omega

end BeonuxTerminalProofs.Budget
