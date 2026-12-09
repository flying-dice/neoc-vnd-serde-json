Feature: Know why something cannot be converted
  As a module developer
  I want to be told why text or data cannot be converted, without my script crashing,
  and a mistake in how I call the library to fail loudly
  So that I can handle bad input and fix bad code

  Scenario Outline: Text that is not JSON is reported
    When I decode <text>
    Then I get nil and a message

    Examples:
      | text             |
      | {bad}            |
      | {"a":1} trailing |
      | empty text       |

  Scenario: Text that is not UTF-8 is reported
    When I decode text that is not UTF-8
    Then I get nil and a message

  Scenario: A syntax error says where the parser stopped
    When I ask what went wrong decoding a document that breaks on its second line
    Then I get the value "syntax at line 2, column 2: key must be a string"

  Scenario: Text after the document is a syntax error
    When I ask what went wrong decoding {"a":1} trailing
    Then I get the value "syntax at line 1, column 9: trailing characters"

  Scenario Outline: Text that ends before the document does is eof
    When I ask what went wrong decoding <text>
    Then I get the value "<said>"

    Examples:
      | text       | said                                                |
      | {"a":      | eof at line 1, column 5: EOF while parsing a value  |
      | [1, 2      | eof at line 1, column 5: EOF while parsing a list   |
      | "open      | eof at line 1, column 5: EOF while parsing a string |
      | empty text | eof at line 1, column 0: EOF while parsing a value  |

  Scenario Outline: Data JSON cannot hold is reported as unsupported
    When I ask what went wrong encoding <value>
    Then I get the value "unsupported"

    Examples:
      | value                            |
      | { f = function() end }           |
      | { [1] = "a", [3] = "c" }         |
      | { [true] = "yes" }               |
      | coroutine.create(function() end) |
      | buffer.create(2)                 |
      | a string that is not UTF-8       |

  Scenario Outline: Why the data is unsupported is in the message
    When I encode <value>
    Then I get nil and a message mentioning "<reason>"

    Examples:
      | value                      | reason       |
      | { f = function() end }     | function     |
      | { [1] = "a", [3] = "c" }   | sparse array |
      | { [true] = "yes" }         | key          |
      | a string that is not UTF-8 | UTF-8        |

  Scenario Outline: Passing the wrong kind of argument is a programming error
    When I call <call>
    Then the call raises "<message>"

    Examples:
      | call                         | message                                 |
      | serde_json.from_str(42)      | serde_json.from_str: argument #1 'text' |
      | serde_json.from_str(nil)     | argument #1 'text'                      |
      | serde_json.from_reader(42)   | argument #1 'reader': expected a Reader |
      | serde_json.to_writer({}, 42) | argument #2 'writer': expected a Writer |
