-- Lua fallback: these modules intentionally use the shared Luau/Lua subset.
package.path="./?.luau;"..package.path
dofile("test.luau")
if arg[1] then
    local R=require("./Receiver")
    local readers,n={},0
    for line in io.lines(arg[1]) do
        local mode,sl,co,buttons,y,exp=line:match("^(%S+)%s+(%d+)%s+(%d+)%s+(%S+)%s+(%S+)%s+(%S+)")
        if mode then
            local key=mode..sl
            readers[key]=readers[key] or R.new(tonumber(sl),mode,{released=-1,pressed=1})
            local b={}
            for v in buttons:gmatch("[^,]+") do b[v]=true end
            local out=readers[key]({slot=tonumber(sl),connected=co=="1",buttons=b,clutch=tonumber(y)})
            local got
            if mode=="h" then got=out.gear else got=out.request end
            assert(tostring(got or ".")==exp,line.." got "..tostring(got))
            n=n+1
        end
    end
    assert(n>0,"empty fixture")
    print("PASS: "..n.." Rust trace frames")
end
