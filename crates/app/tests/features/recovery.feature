Feature: Unsaved work after a crash
  What was typed comes back, and the file is not written behind anyone's back.

  Scenario: Work comes back after the editor is killed
    Given a file "notes.md" containing:
      """
      # Notes
      short
      """
    And I have launched the editor with "notes.md"
    When I type " and unsaved" at the end of line 2
    And I pause long enough for the editor to store my work
    And the editor is killed
    And I start the editor again
    Then the document contains "short and unsaved"
    And there are unsaved changes
    And the editor knows the last run did not end cleanly
    And the file "notes.md" is byte for byte as it was

  Scenario: Quitting is told apart from a crash
    Given a file "notes.md" containing:
      """
      short
      """
    And I have launched the editor with "notes.md"
    When I type " and unsaved" at the end of line 1
    And I quit the editor
    And I start the editor again
    Then the document contains "short and unsaved"
    And the editor knows the last run ended cleanly
    And the file "notes.md" is byte for byte as it was

  Scenario: Saved work is not brought back over the file
    Given a file "notes.md" containing:
      """
      short
      """
    And a file "draft.md" containing:
      """
      draft
      """
    And I have launched the editor with "notes.md"
    When I type " saved" at the end of line 1
    And I pause long enough for the editor to store my work
    And I save
    Then the only change to "notes.md" is " saved" after "short"
    When I pause long enough for the editor to store my work
    And I open "draft.md"
    And I type " still unsaved" at the end of line 1
    And I pause long enough for the editor to store my work
    And the editor is killed
    And another program rewrites "notes.md" as:
      """
      newer
      """
    And I start the editor again
    Then I was not asked anything
    And the document contains "draft still unsaved"
    When I switch to the tab for "notes.md"
    Then the document contains "newer"
    And there are no unsaved changes

  Scenario: The file changed after the crash and I keep my work
    Given a file "notes.md" containing:
      """
      short
      """
    And I have launched the editor with "notes.md"
    And I will answer "keep mine" when asked about a changed file
    When I type " of mine" at the end of line 1
    And I pause long enough for the editor to store my work
    And the editor is killed
    And another program rewrites "notes.md" as:
      """
      theirs, longer
      """
    And I start the editor again
    Then I was asked about the change on-returning
    And the document contains "short of mine"
    And the file "notes.md" is byte for byte as it was

  Scenario: The file changed after the crash and I take the file
    Given a file "notes.md" containing:
      """
      short
      """
    And I have launched the editor with "notes.md"
    And I will answer "reload" when asked about a changed file
    When I type " of mine" at the end of line 1
    And I pause long enough for the editor to store my work
    And the editor is killed
    And another program rewrites "notes.md" as:
      """
      theirs, longer
      """
    And I start the editor again
    Then I was asked about the change on-returning
    And the document contains "theirs, longer"
    And the document does not contain "of mine"
    And the file "notes.md" is byte for byte as it was

  Scenario: A crash straight after saving from the menu asks nothing
    Given a file "notes.md" containing:
      """
      short
      """
    And I have launched the editor with "notes.md"
    When I type " saved" at the end of line 1
    And I leave the editor alone
    And I save from the menu
    And the editor is killed
    And I start the editor again
    Then I was not asked anything
    And the document contains "short saved"
    And there are no unsaved changes

  Scenario: Work done with the mouse alone survives a crash
    Given a file "notes.md" containing:
      """
      short
      """
    And I have launched the editor with "notes.md"
    When I paste " from the menu" from the menu at the end of line 1
    And I leave the editor alone
    And the editor is killed
    And I start the editor again
    Then the document contains "short from the menu"
    And there are unsaved changes
    And the file "notes.md" is byte for byte as it was

  Scenario: Restored work that is saved is not brought back
    Given a file "notes.md" containing:
      """
      short
      """
    And I have launched the editor with "notes.md"
    When I type " and unsaved" at the end of line 1
    And I pause long enough for the editor to store my work
    And the editor is killed
    And I start the editor again
    And I save
    And the editor is killed
    And I start the editor again
    Then I was not asked anything
    And the document contains "short and unsaved"
    And there are no unsaved changes

  Scenario: A restored new document that is closed stays closed
    Given a file "notes.md" containing:
      """
      short
      """
    And I have launched the editor with "notes.md"
    When I start a new document reading "a passing thought"
    And I pause long enough for the editor to store my work
    And the editor is killed
    And I start the editor again
    Then the document contains "a passing thought"
    When I close the tab and discard its work
    And the editor is killed
    And I start the editor again
    Then no tab contains "a passing thought"

  Scenario: Files reopened in the other order keep their own work through a crash
    Given a file "a.md" containing:
      """
      first
      """
    And a file "b.md" containing:
      """
      second
      """
    And I have launched the editor with "b.md"
    And I have opened "a.md"
    When I type " of a" at the end of line 1
    And I switch to the tab for "b.md"
    And I type " of b" at the end of line 1
    And I pause long enough for the editor to store my work
    And the editor is killed
    And I start the editor again with "a.md" and "b.md"
    And the store fails after its next write
    And I pause long enough for the editor to store my work
    And the editor is killed
    And I start the editor again
    And I switch to the tab for "a.md"
    Then the document contains "first of a"
    When I switch to the tab for "b.md"
    Then the document contains "second of b"
