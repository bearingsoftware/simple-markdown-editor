Feature: Opening, editing and saving a file
  What nobody touched is written back exactly as it was.

  Scenario: Saving a file that was not edited
    Given a file "notes.md" with no final line break, containing:
      """
      # Notes

      Both *stars* and _underscores_, **bold** and __bold__.
      A hard break with spaces␣␣
      and one with a backslash\
      the last line
      """
    And I have opened "notes.md"
    When I save
    Then the editor wrote the file "notes.md"
    And the file "notes.md" is byte for byte as it was

  Scenario: Typing changes only what was typed
    Given a file "notes.md" containing:
      """
      # Notes
      Both *stars* and _underscores_.
      A hard break␣␣
      the end
      """
    And I have opened "notes.md"
    When I type " Added." at the end of line 2
    And I save
    Then the only change to "notes.md" is " Added." after "_underscores_."
    And there are no unsaved changes

  Scenario: Copying a word and pasting it elsewhere
    Given a file "notes.md" containing:
      """
      An __unusual__ marker.
      Second line:
      """
    And I have opened "notes.md"
    When I select the word "unusual"
    And I copy the selection
    And I paste at the end of line 2
    And I save
    Then the only change to "notes.md" is "unusual" after "Second line:"

  Scenario: Undoing an edit and saving puts the original back
    Given a file "notes.md" with no final line break, containing:
      """
      one␣␣
      two
      """
    And I have opened "notes.md"
    When I type " more" at the end of line 2
    And I save
    Then the only change to "notes.md" is " more" after "two"
    When I undo
    And I save
    Then the file "notes.md" is byte for byte as it was

  Scenario: Italic between an asterisk and an accented letter
    Given a file "accent.md" containing:
      """
      *é
      """
    And I have opened "accent.md"
    When I put the caret one character before the end of line 1
    And I press Ctrl+I
    And I save
    Then the file "accent.md" now holds:
      """
      **é*
      """
