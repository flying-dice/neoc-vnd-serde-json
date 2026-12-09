-- serde_json's operations for the kit's bench: this module under neoc, the cjson OpenResty ships under LuaJIT. cjson has
-- decode(text) and encode(value), this module from_str(text) and to_string(value), so each side gets one adapter and the
-- same calls run over the documents in workloads.lua. (Lute's own library is the second reference: bench.lute.luau.)
local harness = require("harness")
local workloads = require("workloads")
local from_str, to_string
if jit then
    local cjson = require("cjson")
    from_str, to_string = cjson.decode, cjson.encode
else
    local serde_json = require("serde_json")
    from_str, to_string = serde_json.from_str, serde_json.to_string
end

local operations = {}
for _, size in ipairs({ "small", "large" }) do
    local text = workloads.document(workloads.sizes[size])
    local document = assert(from_str(text))
    table.insert(operations, { name = "decode_" .. size, fn = from_str, input = text })
    table.insert(operations, { name = "encode_" .. size, fn = to_string, input = document, check = from_str })
end
harness.run(operations)
