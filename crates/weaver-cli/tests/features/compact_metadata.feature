Feature: Compact metadata rejects broken skill claims

  The first scenario compares the shipped build artefact with the builder.
  Skill scenarios exercise the checker with injected declarations. The last
  two scenarios exercise the extension builder directly, including its pilot
  path guard. A rejected claim must leave no successful document.

  Scenario: The shipped build artefact matches the checked compact context
    Given the shipped compact agent context artefact
    When the compact metadata is built
    Then the build output matches the shipped artefact bytes
    Then the shipped artefact matches the direct upstream bridge result
    Then the shipped artefact declares the expected invocation paths exactly once
    Then the pilot requires only the uri and position flags
    Then no skill manifest is declared

  Scenario: An absent declaration passes with zero references
    Given the pilot record declares no skill manifests
    When the compact metadata is checked
    Then the check succeeds with zero resolved references
    Then a compact document is produced

  Scenario: A populated declaration resolves with positive coverage
    Given a pilot declaration claiming the flags "uri" and "position"
    When the compact metadata is checked
    Then the check succeeds and resolves one reference
    Then a compact document is produced

  Scenario: A declaration naming an unknown flag is rejected
    Given a pilot declaration claiming the flag "unknown-flag"
    When the compact metadata is checked
    Then the check fails with code "skill.unknown_flag"
    Then no compact document is produced

  Scenario: A declaration naming a dashed flag is rejected
    Given a pilot declaration claiming the flag "--position"
    When the compact metadata is checked
    Then the check fails with code "skill.unknown_flag"
    Then no compact document is produced

  Scenario: A declaration naming a root-only flag is rejected
    Given a pilot declaration claiming the flag "config-path"
    When the compact metadata is checked
    Then the check fails with code "skill.unknown_flag"
    Then no compact document is produced

  Scenario: A declaration citing another resource is rejected
    Given a pilot declaration citing another resource as its path
    When the compact metadata is checked
    Then the check fails with code "pilot.path.not_cited"
    Then no compact document is produced

  Scenario: A declaration citing the display label instead of the path is rejected
    Given a pilot declaration citing the display label as its path
    When the compact metadata is checked
    Then the check fails with code "pilot.path.not_cited"
    Then no compact document is produced

  Scenario: Two declarations sharing an identifier are rejected
    Given two pilot declarations sharing one identifier
    When the compact metadata is checked
    Then the check fails with code "skill.duplicate_manifest_id"
    Then no compact document is produced

  Scenario: A declaration naming an unlisted skill is rejected
    Given a pilot declaration naming an unlisted skill
    When the compact metadata is checked
    Then the check fails with code "manifest.undeclared"
    Then no compact document is produced

  Scenario: An invalid example binding is rejected
    Given a pilot declaration claiming the flag "uri"
    Given an example bound to a missing command reference
    When the compact metadata is checked
    Then the check fails with code "skill.example.unbound_reference"
    Then the example remains unbound
    Then no compact document is produced

  Scenario: An unsupported example extraction reports partial coverage
    Given a pilot declaration claiming the flag "uri"
    Given an example whose extraction is unsupported
    When the compact metadata is checked
    Then the check reports partial coverage with no findings
    Then no compact document is produced

  Scenario: A policy denial under deny is reported
    Given a pilot declaration claiming the flag "uri"
    Given the command surface marks the pilot verb as off-policy
    Given the agent policy denies policy findings
    When the compact metadata is checked
    Then the check fails with code "skill.policy.noncanonical_verb"
    Then no compact document is produced

  Scenario: A changed capability leaves the generic document unchanged
    Given a pilot record whose capability identifier is changed
    When the compact metadata is checked
    Then both compact documents serialize identically and the record differs

  Scenario: The build guard rejects a missing pilot path
    Given a pilot record naming a command the tree does not contain
    When the compact metadata is checked
    Then the build guard reports a missing pilot path
    Then no compact document is produced
