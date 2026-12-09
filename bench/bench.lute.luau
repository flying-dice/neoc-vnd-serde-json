-- serde_json's Lute reference: the same operations as bench.lua, through Lute's own JSON library (`@std/json`) over the same
-- documents. Lute hands a script its arguments through @lute/process, so the script passes them to the harness (the
-- kit's runtime=lute among them). `@std/json` writes its objects with spaces and in an order of its own, so an encode
-- is compared by what it reads back as, which is what bench.lua's `check` does too.
local harness = require("./harness")
local workloads = require("./workloads")
local json = require("@std/json")
local process = require("@lute/process")

-- `@std/json` tags every object with a userdata key of its own, which the harness cannot sort: what an operation is
-- compared by is the same value without it (a JSON null, a userdata, stays one).
local function plain(value: any): any
	if type(value) ~= "table" then
		return value
	end
	local copy = {}
	for key, item in value do
		if type(key) ~= "userdata" then
			copy[key] = plain(item)
		end
	end
	return copy
end

local operations = {}
for _, size in ipairs({ "small", "large" }) do
	local text = workloads.document(workloads.sizes[size])
	local document = json.deserialize(text)
	table.insert(operations, { name = "decode_" .. size, fn = json.deserialize, input = text, check = plain })
	table.insert(operations, {
		name = "encode_" .. size,
		fn = json.serialize,
		input = document,
		check = function(written: string): any
			return plain(json.deserialize(written))
		end,
	})
end
harness.run(operations, process.args)
