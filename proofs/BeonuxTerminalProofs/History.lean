/-
  SPDX-FileCopyrightText: 2026 Sebastien Rousseau
  SPDX-License-Identifier: MIT OR Apache-2.0

  The lines that are kept above the screen: `src/history.rs`.
-/
namespace BeonuxTerminalProofs.History

/-- Lines in a page, `PAGE`. -/
abbrev page : Nat := 256

/-- How many full pages have to stay, `most.div_ceil(PAGE)`. -/
def needed (most : Nat) : Nat := (most + page - 1) / page

/-- The number of pages, the lines in the last one, and the number of the first line. -/
structure History where
  pages : Nat
  last : Nat
  start : Nat

/-- `push`: a line goes into the last page, or into a new one. That one may be the oldest, emptied. -/
def push (most : Nat) (h : History) : History :=
  if h.pages = 0 ∨ h.last = page then
    if h.pages ≤ needed most then ⟨h.pages + 1, 1, h.start⟩ else ⟨h.pages, 1, h.start + page⟩
  else ⟨h.pages, h.last + 1, h.start⟩

/-- How many lines are kept, the length of `numbers`. -/
def kept (h : History) : Nat := (h.pages - 1) * page + h.last

/-- The history after so many lines. -/
def after (most : Nat) : Nat → History
  | 0 => ⟨0, 0, 0⟩
  | n + 1 => push most (after most n)

/-- What holds after every line. -/
theorem shape (most n : Nat) :
    let h := after most n
    (n = 0 ∧ h.pages = 0 ∧ h.last = 0 ∧ h.start = 0) ∨
      (1 ≤ h.pages ∧ h.pages ≤ needed most + 1 ∧ 1 ≤ h.last ∧ h.last ≤ page ∧
        h.start + kept h = n ∧ (h.start = 0 ∨ h.pages = needed most + 1)) := by
  induction n with
  | zero => simp [after]
  | succ n ih =>
    simp only [after, push, kept, page] at ih ⊢
    split
    · split <;> simp only [] <;> omega
    · simp only []; omega

/-- The history never holds two pages more than was asked for, whatever a program writes. -/
theorem never_two_pages_more (most n : Nat) : kept (after most n) < most + 2 * page := by
  have h := shape most n
  simp only [kept, needed, page] at h ⊢
  omega

/-- It never holds fewer lines than was asked for, once there were so many. -/
theorem never_fewer_than_asked (most n : Nat) : min n most ≤ kept (after most n) := by
  have h := shape most n
  simp only [kept, needed, page] at h ⊢
  omega

/-- The first line that is kept and the number of kept lines give all lines that ever came, so a
line never changes its number. -/
theorem numbers_stay (most n : Nat) : (after most n).start + kept (after most n) = n := by
  have h := shape most n
  simp only [kept, page] at h ⊢
  omega

end BeonuxTerminalProofs.History
