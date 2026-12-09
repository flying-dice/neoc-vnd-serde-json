-- The documents serde_json is measured and specified with, defined once. Plain Lua that runs unchanged under neoc
-- (Luau) and OpenResty's LuaJIT: bench.lua times decoding and encoding them against cjson, benches/units.rs counts
-- the instructions of the same calls, and sizes.feature round-trips documents from 4 KB to 5 MB.
local workloads = {}

-- One record holding every kind of JSON value: an object, nesting, an array of mixed values, an empty array and an
-- empty object, text with escapes and non-ASCII, a negative number, a fraction, an exponent, true, false and null.
local record = '{"id":%d,"name":"item-%d","text":"Zo\\u00eb \\"quoted\\" \\\\ ✓\\nline two",'
    .. '"negative":-%d,"fraction":%d.25,"exponent":1.5e3,"yes":true,"no":false,"none":null,'
    .. '"list":[1,"two",3.5,false,null],"empty_list":[],"empty_object":{},'
    .. '"nested":{"deep":{"deeper":[{"key":"value"}]}}}'

-- A JSON document of at least `bytes` bytes: {"records":[...]}, repeating the record.
function workloads.document(bytes)
    local records, size = {}, 0
    while size < bytes do
        local i = #records + 1
        records[i] = string.format(record, i, i, i, i)
        size = size + #records[i] + 1
    end
    return '{"records":[' .. table.concat(records, ",") .. "]}"
end

-- The documents the benches time: small enough that the cost of a call shows, large enough that the cost per value
-- does.
workloads.sizes = { small = 4 * 1024, large = 512 * 1024 }

return workloads
