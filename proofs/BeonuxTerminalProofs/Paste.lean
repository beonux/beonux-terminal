/-
  SPDX-FileCopyrightText: 2026 Sebastien Rousseau
  SPDX-License-Identifier: MIT OR Apache-2.0

  Text from the clipboard: `pasted` in `src/keys.rs`.
-/
namespace BeonuxTerminalProofs.Paste

/-- What Unicode calls a control, as `char::is_control`. -/
def isControl (one : Char) : Bool :=
  one.toNat < 0x20 || (0x7F ≤ one.toNat && one.toNat < 0xA0)

/-- Every end of a line becomes the one that Enter sends. -/
def withEnter : List Char → List Char
  | '\r' :: '\n' :: rest => '\r' :: withEnter rest
  | '\n' :: rest => '\r' :: withEnter rest
  | one :: rest => one :: withEnter rest
  | [] => []

/-- What is left of a text. -/
def clean (text : List Char) : List Char :=
  (withEnter text).filter fun one => !isControl one || one == '\r' || one == '\t'

/-- The only controls that a program receives are the end of a line and a tab. -/
theorem only_two_controls (text : List Char) :
    ∀ one ∈ clean text, isControl one = true → one = '\r' ∨ one = '\t' := by
  intro one h control
  have kept := (List.mem_filter.mp h).2
  simpa [control] using kept

/-- No escape is left, so no text can end the frame `ESC [ 201 ~` that says it was pasted. -/
theorem no_escape (text : List Char) : '\x1b' ∉ clean text := by
  intro h
  have := only_two_controls text _ h (by decide)
  revert this
  decide

/-- Text without controls stays as it is. -/
theorem plain_text_stays (text : List Char) (plain : ∀ one ∈ text, isControl one = false) :
    clean text = text := by
  have same : ∀ text : List Char, (∀ one ∈ text, isControl one = false) → withEnter text = text := by
    intro text
    fun_induction withEnter text with
    | case1 rest => intro h; exact absurd (h '\r' (by simp)) (by decide)
    | case2 rest => intro h; exact absurd (h '\n' (by simp)) (by decide)
    | case3 one rest _ _ ih => intro h; rw [ih fun other o => h other (by simp [o])]
    | case4 => intro _; rfl
  rw [clean, same text plain, List.filter_eq_self]
  intro one h
  simp [plain one h]

end BeonuxTerminalProofs.Paste
