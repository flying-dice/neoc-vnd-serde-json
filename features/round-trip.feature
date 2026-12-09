Feature: Edit a JSON document without corrupting it
  As a module developer
  I want a document I read and write again to come back the same
  So that I can read a file or a response, change it, and write it back

  Scenario: A document survives reading and writing
    When the JSON {"name":"ada","tags":["a","b"],"port":null,"ratio":0.5} is decoded and encoded again
    Then I get JSON equivalent to {"name":"ada","tags":["a","b"],"port":null,"ratio":0.5}

  Scenario: An empty array stays an array, and an empty object an object
    When the JSON {"ports":[],"labels":{}} is decoded and encoded again
    Then I get JSON equivalent to {"ports":[],"labels":{}}

  Scenario: A document comes back with its keys sorted
    When the JSON {"b":1,"a":{"d":2,"c":3}} is decoded and encoded again
    Then I get the JSON {"a":{"c":3,"d":2},"b":1}

  Scenario: Data survives writing and reading
    When the value { name = "ada", tags = { "a", "b" }, nested = { depth = 2 } } is encoded and decoded again
    Then I get the value { name = "ada", tags = { "a", "b" }, nested = { depth = 2 } }

  Scenario: Pretty output reads back as the same data
    When the value { name = "ada", tags = { "a", "b" } } is written as pretty JSON and read again
    Then I get the value { name = "ada", tags = { "a", "b" } }
