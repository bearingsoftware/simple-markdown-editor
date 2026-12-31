Feature: A file changed by another program
  Their bytes are never written over without an answer.

  Background:
    Given a file "notes.md" containing:
      """
      shared
      """
    And I have opened "notes.md"

  Scenario: With nothing unsaved the new contents are simply shown
    When another program rewrites "notes.md" as:
      """
      theirs, longer
      """
    And I return to the editor
    Then the document contains "theirs, longer"
    And I was not asked anything

  Scenario: Returning with unsaved work and keeping it
    Given I will answer "keep mine" when asked about a changed file
    When I type " mine" at the end of line 1
    And another program rewrites "notes.md" as:
      """
      theirs, longer
      """
    And I return to the editor
    Then I was asked about the change on-returning
    And the document contains "shared mine"
    And the file "notes.md" is byte for byte as it was

  Scenario: Cancelling a save writes nothing
    Given I will answer "cancel" when asked about a changed file
    When I type " mine" at the end of line 1
    And another program rewrites "notes.md" as:
      """
      theirs, longer
      """
    And I save
    Then I was asked about the change on-saving
    And the file "notes.md" is byte for byte as it was
    And there are unsaved changes
    And the document contains "shared mine"

  Scenario: Reloading instead of saving drops my edit
    Given I will answer "reload" when asked about a changed file
    When I type " mine" at the end of line 1
    And another program rewrites "notes.md" as:
      """
      theirs, longer
      """
    And I save
    Then I was asked about the change on-saving
    And the file "notes.md" is byte for byte as it was
    And the document does not contain "mine"
    And there are no unsaved changes

  Scenario: Overwriting is done only when I say so
    Given I will answer "overwrite" when asked about a changed file
    When I type " mine" at the end of line 1
    And another program rewrites "notes.md" as:
      """
      theirs, longer
      """
    And I save
    Then I was asked about the change on-saving
    And the file "notes.md" now holds:
      """
      shared mine
      """
