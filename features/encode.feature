Feature: Write my data as JSON
  As a module developer
  I want to pass my Luau data to serde_json and get JSON text back
  So that I can send it to an API, write it to a file or log it

  Scenario: A table with names becomes an object
    When I encode { name = "ada", admin = true }
    Then I get the JSON {"admin":true,"name":"ada"}

  Scenario: Object keys are written in sorted order
    When I encode { zulu = 1, alpha = 2, mike = 3, bravo = 4 }
    Then I get the JSON {"alpha":2,"bravo":4,"mike":3,"zulu":1}

  Scenario: A table with keys 1 to n becomes an array
    When I encode { "build", "release", 3 }
    Then I get the JSON ["build","release",3]

  Scenario: Nested data keeps its shape
    When I encode { user = { login = "ada", tags = { "a", "b" } } }
    Then I get the JSON {"user":{"login":"ada","tags":["a","b"]}}

  Scenario: An empty table is an empty object
    When I encode {}
    Then I get the JSON {}

  Scenario: Number keys in an object are written as text
    When I encode { [1] = "a", [2] = "b", note = "c" }
    Then I get JSON equivalent to {"1":"a","2":"b","note":"c"}

  Scenario: A fractional number key is written as text too
    When I encode { [1.5] = "x" }
    Then I get the JSON {"1.5":"x"}

  Scenario: serde_json.null writes null
    When I encode { port = serde_json.null }
    Then I get the JSON {"port":null}

  Scenario Outline: Plain values are written as JSON values
    When I encode <value>
    Then I get the JSON <json>

    Examples:
      | value | json  |
      | nil   | null  |
      | 42    | 42    |
      | -7    | -7    |
      | 3.0   | 3     |
      | 1.5   | 1.5   |
      | true  | true  |
      | "ada" | "ada" |

  Scenario Outline: A number that is not finite is written as null
    When I encode { value = <number> }
    Then I get the JSON {"value":null}

    Examples:
      | number    |
      | 0 / 0     |
      | math.huge |

  Scenario: Quotes and line breaks in text are escaped
    When I encode 'say "hi"\n'
    Then I get the JSON "say \"hi\"\n"

  Scenario: Pretty output is indented by two spaces over several lines
    When I write { b = { true }, a = 1 } as pretty JSON
    Then I get the value '{\n  "a": 1,\n  "b": [\n    true\n  ]\n}'
