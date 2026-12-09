Feature: Read and write JSON through a reader and a writer
  As a module developer
  I want to read a document from a std:io Reader and write one to a std:io Writer
  So that I can read a file or a socket, or write to one, without building the text myself

  Scenario: A document is read from a std:io Reader to its end
    When I read {"name":"ada","tags":["a","b"],"port":null} from a std:io reader
    Then the result is { name = "ada", port = serde_json.null, tags = { "a", "b" } }

  Scenario: Only what is left of a std:io Reader is read
    When I read the rest of a std:io reader that held a line, then {"rest":true}
    Then the result is { rest = true }

  Scenario: Text that is not JSON in a std:io Reader is reported where it stopped
    When I ask what went wrong reading a document that breaks on its second line from a std:io reader
    Then the result is "syntax at line 2, column 2: key must be a string"

  Scenario: A std:io Writer is not a Reader
    When I read from a std:io writer
    Then the call raises, saying "argument #1 'reader': expected a Reader"

  Scenario: A document is written to a std:io Writer
    When I write { result = "ok", list = { 1, 2 } } to a std:io writer
    Then the result is '{"list":[1,2],"result":"ok"}'

  Scenario: Nothing is written to a std:io Writer when the value cannot be encoded
    When I write data nested 200 levels deep to a std:io writer, and ask what it kept
    Then the result is "too_deep, nothing written"

  Scenario: A std:io Reader is not a Writer
    When I write { a = 1 } to a std:io reader
    Then the call raises, saying "argument #2 'writer': expected a Writer"

  Scenario: A table of functions stands in for a Reader
    When I call serde_json.from_reader({ read_all = function() return '{"x":[1,2]}' end })
    Then I get the value { x = { 1, 2 } }

  Scenario: A table of functions stands in for a Writer
    When I call (function() local out = {} serde_json.to_writer({ ok = true }, { write = function(_, data) table.insert(out, data) return true end }) return table.concat(out) end)()
    Then I get the value '{"ok":true}'

  Scenario: A reader that reports an error is an io error
    When I ask what went wrong reading from a table whose read_all returns nil and "disk gone"
    Then I get the value "io: disk gone"

  Scenario: A writer that reports an error is an io error
    When I ask what went wrong writing to a table whose write returns nil and "read-only"
    Then I get the value "io: read-only"
