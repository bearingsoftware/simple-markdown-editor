Feature: Find and replace
  Only the matches change, and one undo takes a replacement back.

  Background:
    Given a file "pets.md" with no final line break, containing:
      """
      a __cat__ and a cat␣␣
      another *cat*
      """
    And I have opened "pets.md"

  Scenario: Replace changes one match
    When I search to replace "cat" with "dog"
    And I press Replace
    And I press Replace
    And I close the search bar
    And I save
    Then the file "pets.md" now holds, with no final line break:
      """
      a __dog__ and a cat␣␣
      another *cat*
      """

  Scenario: Replace All changes every match
    When I search to replace "cat" with "dog"
    Then the search bar counts 3 matches
    When I press Replace All
    And I close the search bar
    And I save
    Then the file "pets.md" now holds, with no final line break:
      """
      a __dog__ and a dog␣␣
      another *dog*
      """

  Scenario: One undo restores every byte after Replace All
    When I search to replace "cat" with "ferret"
    And I press Replace All
    And I close the search bar
    And I save
    Then the file "pets.md" now holds, with no final line break:
      """
      a __ferret__ and a ferret␣␣
      another *ferret*
      """
    When I undo
    And I save
    Then the file "pets.md" is byte for byte as it was

  Scenario: A search with no match changes nothing
    When I search to replace "horse" with "dog"
    Then the search bar counts 0 matches
    When I press Replace
    And I press Replace All
    And I close the search bar
    Then there are no unsaved changes
    When I save
    Then the editor wrote the file "pets.md"
    And the file "pets.md" is byte for byte as it was
