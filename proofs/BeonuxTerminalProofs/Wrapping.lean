/-
  SPDX-FileCopyrightText: 2026 Sebastien Rousseau
  SPDX-License-Identifier: MIT OR Apache-2.0

  Lines that are cut to a new width: `src/screen/wrapping.rs`.
-/
namespace BeonuxTerminalProofs.Wrapping

variable {α : Type} (width : α → Nat)

/-- The columns of a text. -/
def columnsOf (text : List α) : Nat := (text.map width).sum

/-- `cut_long`: `piece` is the line that is being filled, and `rest` is still to come. -/
def cut (columns : Nat) (piece : List α) : List α → List (List α)
  | [] => [piece]
  | one :: rest =>
    if 0 < columnsOf width piece ∧ columns < columnsOf width piece + width one then
      piece :: cut columns [one] rest
    else cut columns (piece ++ [one]) rest

/-- No character is lost, doubled or moved. -/
theorem loses_nothing (columns : Nat) (piece text : List α) :
    (cut width columns piece text).flatten = piece ++ text := by
  induction text generalizing piece with
  | nil => simp [cut]
  | cons one rest ih =>
    unfold cut
    split <;> simp [ih]

/-- A new width and then another one give the same lines as the second one alone. -/
theorem there_and_back (first second : Nat) (text : List α) :
    cut width second [] (cut width first [] text).flatten = cut width second [] text := by
  simp [loses_nothing]

/-- Every line fits, if every character does. -/
theorem every_line_fits (columns : Nat) (piece text : List α)
    (small : ∀ one ∈ text, width one ≤ columns) (fits : columnsOf width piece ≤ columns) :
    ∀ line ∈ cut width columns piece text, columnsOf width line ≤ columns := by
  induction text generalizing piece with
  | nil => simpa [cut] using fits
  | cons one rest ih =>
    have own := small one (by simp)
    have others : ∀ other ∈ rest, width other ≤ columns := fun other h => small other (by simp [h])
    unfold cut
    split
    · intro line h
      rcases List.mem_cons.mp h with h | h
      · exact h ▸ fits
      · exact ih [one] others (by simpa [columnsOf] using own) line h
    · rename_i h
      refine ih (piece ++ [one]) others ?_
      simp only [columnsOf, List.map_append, List.sum_append, List.map_cons, List.map_nil,
        List.sum_cons, List.sum_nil] at h ⊢
      omega

end BeonuxTerminalProofs.Wrapping
