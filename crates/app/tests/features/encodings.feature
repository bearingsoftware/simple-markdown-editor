Feature: Encodings and line breaks
  A file keeps the encoding and the line breaks it came with.

  Scenario: A byte-order mark survives an edit
    Given a file "bom.md" saved as "UTF-8 with BOM", containing:
      """
      first
      second
      """
    And I have opened "bom.md"
    When I type "!" at the end of line 2
    And I save
    Then the only change to "bom.md" is "!" after "second"

  Scenario: A UTF-16 file stays UTF-16
    Given a file "wide.md" saved as "UTF-16 LE", containing:
      """
      café
      second
      """
    And I have opened "wide.md"
    When I type " au lait" at the end of line 1
    And I save
    Then the only change to "wide.md" is " au lait" after "café"

  Scenario: A Windows-1252 file is reopened and edited
    Given a file "legacy.txt" saved as "windows-1252", containing:
      """
      café
      naïve
      """
    And I have opened "legacy.txt"
    When I reopen the file as "windows-1252"
    And I type " déjà" at the end of line 2
    And I save
    Then the only change to "legacy.txt" is " déjà" after "naïve"

  Scenario: A new line in a Windows file ends the Windows way
    Given a file "win.md" with Windows line breaks, containing:
      """
      one
      two
      """
    And I have opened "win.md"
    When I add a line reading "between" after line 1
    And I save
    Then the only change to "win.md" is a Windows line break, then "between", after "one"

  Scenario: Formatting a Windows file writes Windows line breaks
    Given a file "win.md" with Windows line breaks, containing:
      """
      one
      two
      """
    And I have opened "win.md"
    When I insert a horizontal rule after line 1
    And I save
    Then the file "win.md" now holds, with Windows line breaks:
      """
      one

      ---

      two
      """

  Scenario: A table row added to an old Mac file ends the old Mac way
    Given a file "mac.md" with old Mac line breaks, containing:
      """
      | a   |
      | --- |
      | c   |
      """
    And I have opened "mac.md"
    When I insert a table row below line 3
    And I save
    Then the file "mac.md" now holds, with old Mac line breaks:
      """
      | a   |
      | --- |
      | c   |
      |     |
      """

  Scenario: Mixed line breaks survive an edit
    Given a file "mixed.md" with these lines:
      | alpha | Windows |
      | beta  | Unix    |
      | gamma | old Mac |
      | delta | Unix    |
    And I have opened "mixed.md"
    When I type " edited" at the end of line 2
    And I save
    Then the only change to "mixed.md" is " edited" after "beta"

  Scenario: A character the encoding cannot hold is not silently lost
    Given a file "legacy.txt" saved as "windows-1252", containing:
      """
      café
      """
    And I have opened "legacy.txt"
    When I reopen the file as "windows-1252"
    And I type " 汉" at the end of line 1
    And I save
    Then I am told the file could not be saved
    And the file "legacy.txt" is byte for byte as it was
    And there are unsaved changes
    And the document contains "汉"
    When I choose to save it as "UTF-8"
    And I save
    Then there are no unsaved changes
    And the file "legacy.txt" now holds:
      """
      café 汉
      """
