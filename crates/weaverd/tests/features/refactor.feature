Feature: Act refactor

  Scenario: Refactor applies a valid plugin diff with an explicit rope provider
    Given a workspace file for refactoring
    And a valid act refactor request for rope
    When the act refactor command executes
    Then the refactor command succeeds
    And the target file is updated
    And the stderr stream contains "\"type\":\"CapabilityResolution\""
    And the stderr stream contains "\"selected_provider\":\"rope\""

  Scenario: Refactor applies a valid plugin diff with an explicit rust-analyzer provider
    Given a workspace file for refactoring
    And a valid act refactor request for rust-analyzer
    When the act refactor command executes
    Then the refactor command succeeds
    And the target file is updated
    And the stderr stream contains "\"selected_provider\":\"rust-analyzer\""

  Scenario: Refactor reports plugin runtime failures
    Given a workspace file for refactoring
    And a valid act refactor request for rope
    And a runtime error from the refactor plugin
    When the act refactor command executes
    Then the refactor command fails with status 1
    And the target file is unchanged
    And the stderr stream contains "act refactor failed"

  Scenario: Refactor rejects malformed plugin diffs
    Given a workspace file for refactoring
    And a valid act refactor request for rope
    And a malformed diff response from the refactor plugin
    When the act refactor command executes
    Then the refactor command fails with status 1
    And the target file is unchanged

  Scenario: Refactor rejects successful plugin responses without diffs
    Given a workspace file for refactoring
    And a valid act refactor request for rope
    And a non-diff success response from the refactor plugin
    When the act refactor command executes
    Then the refactor command fails with status 1
    And the target file is unchanged
    And the stderr stream contains "did not return diff output"

  Scenario: Refactor refuses unsupported languages deterministically
    Given a workspace file for refactoring
    And an unsupported-language act refactor request
    When the act refactor command executes
    Then the refactor command fails with status 1
    And the target file is unchanged
    And the stderr stream contains "\"refusal_reason\":\"unsupported_language\""

  Scenario: Refactor refuses explicit provider mismatches deterministically
    Given a workspace file for refactoring
    And a Python act refactor request with an incompatible provider override
    When the act refactor command executes
    Then the refactor command fails with status 1
    And the target file is unchanged
    And the stderr stream contains "\"refusal_reason\":\"explicit_provider_mismatch\""

  Scenario: Historical Python migration example fails without a provider
    Given the migration guide example provider-migration-python-before targets a Python workspace file
    When the act refactor command executes
    Then the refactor command fails with status 1
    And the target file is unchanged
    And the dispatch error contains "requires --provider <plugin>"

  Scenario: Historical Rust migration example fails without a provider
    Given the migration guide example provider-migration-rust-before targets a Rust workspace file
    When the act refactor command executes
    Then the refactor command fails with status 1
    And the target file is unchanged
    And the dispatch error contains "requires --provider <plugin>"

  Scenario: Registry routing refuses a mismatched explicit provider
    Given a workspace file for refactoring
    And a Python act refactor request naming rust-analyzer with registry routing
    When the act refactor command executes
    Then the refactor command fails with status 1
    And the target file is unchanged
    And the stderr stream contains "\"refusal_reason\":\"explicit_provider_mismatch\""

  Scenario: Updated Python migration example selects rope and warns about offset
    Given the migration guide example provider-migration-python-after targets a Python workspace file
    When the act refactor command executes
    Then the refactor command succeeds
    And the routed patch target is updated
    And the stderr stream contains "\"selected_provider\":\"rope\""
    And the stderr stream contains "\"requested_provider\":\"rope\""
    And the stderr stream contains "\"selection_mode\":\"explicit_provider\""
    And the stderr stream contains "Warning: 'offset=' is deprecated"

  Scenario: Updated Rust migration example selects rust-analyzer and warns about offset
    Given the migration guide example provider-migration-rust-after targets a Rust workspace file
    When the act refactor command executes
    Then the refactor command succeeds
    And the routed patch target is updated
    And the stderr stream contains "\"selected_provider\":\"rust-analyzer\""
    And the stderr stream contains "\"requested_provider\":\"rust-analyzer\""
    And the stderr stream contains "\"selection_mode\":\"explicit_provider\""
    And the stderr stream contains "Warning: 'offset=' is deprecated"
