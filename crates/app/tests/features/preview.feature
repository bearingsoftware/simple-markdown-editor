Feature: Preview, source and tables
  How a file looks never changes what is in it.

  Scenario: Preview draws no Markdown syntax
    Given a file "notes.md" containing:
      """
      # Title

      Some **bold** and `code`.
      """
    And I have opened "notes.md"
    Then the preview is what is showing
    And the screen shows "Some bold and code."
    And the screen does not show "**"
    And the screen does not show "# Title"

  Scenario: Source view draws the file as written
    Given a file "notes.md" containing:
      """
      # Title

      Some **bold** and `code`.
      """
    And I have opened "notes.md"
    When I switch between preview and source
    Then the screen shows "# Title"
    And the screen shows "Some **bold** and `code`."

  Scenario: A table is laid out as a grid
    Given a file "keys.md" containing:
      """
      | Keys | Does |
      | ---- | ---- |
      | Ctrl+B | Bold |
      """
    And I have opened "keys.md"
    Then the table is drawn as a grid with these cells:
      | Keys   | Does |
      | Ctrl+B | Bold |
    And the screen does not show "|"
    And the screen does not show "----"

  Scenario: Looking at both views leaves the file alone
    Given a file "keys.md" with no final line break, containing:
      """
      # Keys

      | Keys|Does    |
      |:---|---:|
      | Ctrl+B |  **Bold** |
      """
    And I have opened "keys.md"
    When I switch between preview and source
    Then the screen shows "# Keys"
    When I switch between preview and source
    Then the screen does not show "# Keys"
    And there are no unsaved changes
    When I save
    Then the editor wrote the file "keys.md"
    And the file "keys.md" is byte for byte as it was
