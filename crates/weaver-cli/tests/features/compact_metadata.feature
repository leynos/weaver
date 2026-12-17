Feature: Compact metadata rejects broken skill claims

  The build writes the compact agent context only after validating the pilot
  capability record and its skill claims. A declaration that names the wrong
  command, an unknown flag, or a skill the record does not list must fail the
  build, and no successful document may be produced.

  Scenario: A declaration naming an unknown flag is rejected
    Given a pilot declaration claiming the flag "unknown-flag"
    When the compact metadata is checked
    Then the check fails with code "skill.unknown_flag"

  Scenario: A declaration naming a root-only flag is rejected
    Given a pilot declaration claiming the flag "config-path"
    When the compact metadata is checked
    Then the check fails with code "skill.unknown_flag"

  Scenario: Two declarations sharing an identifier are rejected
    Given two pilot declarations sharing one identifier
    When the compact metadata is checked
    Then the check fails with code "skill.duplicate_manifest_id"

  Scenario: A declaration citing the display label instead of the path is rejected
    Given a pilot declaration citing the display label as its path
    When the compact metadata is checked
    Then the check fails with code "pilot.path.not_cited"

  Scenario: An absent pilot command fails the build
    Given a pilot record naming a command the tree does not contain
    When the compact metadata is built
    Then the build fails because the pilot path is missing

  Scenario: A correct declaration resolves with positive coverage
    Given a pilot declaration claiming the flags "uri" and "position"
    When the compact metadata is checked
    Then the check succeeds and resolves one reference
