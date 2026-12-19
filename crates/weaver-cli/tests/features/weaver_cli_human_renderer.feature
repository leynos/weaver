Feature: Localized human output for definitions get

  # Steps append --uri and --position. Background stores the payload; each When
  # starts its own fake daemon, which accepts one connection.
  Background:
    Given a fake daemon prepared with two definitions

  # EP-M3
  Scenario: Plain output is labelled text
    Given standard output is a terminal
    When the operator runs "definitions get --plain"
    Then stdout contains "Definition 1 of 2"
    And stdout contains "(definition): "
    And stdout is ASCII and contains no escape character

  # EP-M3
  Scenario: A translated catalogue changes prose but not values
    Given standard output is a terminal
    And the pseudo-locale localizer is injected
    When the operator runs "definitions get --plain"
    Then stdout contains the pseudo-localized line label
    And stdout contains the unmodified definition path

  # EP-M3
  Scenario: No definitions were found
    Given the fake daemon emits no definitions
    And standard output is a terminal
    When the operator runs "definitions get --plain"
    Then stdout contains "No definitions found."
    And the CLI exits with code 0

  # EP-M3
  Scenario: Source text cannot be read
    Given the first definition names a missing file
    And standard output is a terminal
    When the operator runs "definitions get --plain"
    Then stdout contains a localized note for that definition
    And stdout contains "Definition 2 of 2"

  # EP-M3
  Scenario: The daemon reports a failure
    Given the fake daemon emits an error with status 1
    And standard output is a terminal
    When the operator runs "definitions get --plain"
    Then stderr contains the daemon message on its own line
    And the CLI exits with code 1

  # EP-M3
  Scenario: The response ends without an exit message
    Given the fake daemon emits a definition and closes
    And standard output is a terminal
    When the operator runs "definitions get --plain"
    Then stdout contains "Definition 1 of 1"
    And the CLI exits with code 1

  # EP-M4
  Scenario: A wide terminal shows a headed table and context
    Given standard output is a terminal 100 columns wide
    When the operator runs "definitions get"
    Then stdout contains a heading naming file, line, and column
    And stdout contains "^ definition"

  # EP-M4
  Scenario: A narrow terminal shows labelled blocks
    Given standard output is a terminal 24 columns wide
    When the operator runs "definitions get"
    Then stdout contains "Definition 1 of 2"
    And no stdout line is wider than 24 columns

  # EP-M4
  Scenario Outline: An invalid width is rejected before connecting
    Given the fake daemon is expected to stay idle
    When the operator supplies width "5" through <source>
    Then stderr names "<source>" and the accepted range
    And the fake daemon stayed idle

    Examples:
      | source          |
      | --width         |
      | WEAVER_WIDTH    |
      | the file's path |

  # EP-M5
  Scenario: NO_COLOR is respected
    Given standard output is a terminal 100 columns wide
    And NO_COLOR is set
    When the operator runs "definitions get"
    Then stdout contains no escape character

  # EP-M5
  Scenario: An explicit flag overrides NO_COLOR
    Given standard output is a terminal 100 columns wide
    And NO_COLOR is set
    When the operator runs "definitions get --color always"
    Then stdout contains a colour sequence

  # EP-M5
  Scenario: JSON output ignores presentation settings
    Given standard output is a terminal 100 columns wide
    When the operator runs "--output json definitions get --plain --color always"
    Then stdout is the daemon payload unchanged
