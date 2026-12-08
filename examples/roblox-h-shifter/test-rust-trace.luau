local data=[=[h	1	1	ButtonL3	-1	0
h	1	1	ButtonL3	-1	0
h	1	1	ButtonL3	1	0
h	1	1	ButtonL3,DPadUp	0	1
h	1	1	ButtonL3,DPadUp	-0.5	1
h	1	1	ButtonL3	0.5	0
h	1	1	ButtonL3,DPadDown	0	2
h	1	1	ButtonL3,DPadDown	-0.5	2
h	1	1	ButtonL3	0.5	0
h	1	1	ButtonL3,DPadLeft	0	3
h	1	1	ButtonL3,DPadLeft	-0.5	3
h	1	1	ButtonL3	0.5	0
h	1	1	ButtonL3,DPadRight	0	4
h	1	1	ButtonL3,DPadRight	-0.5	4
h	1	1	ButtonL3	0.5	0
h	1	1	ButtonL3,ButtonA	0	5
h	1	1	ButtonL3,ButtonA	-0.5	5
h	1	1	ButtonL3	0.5	0
h	1	1	ButtonL3,ButtonB	0	6
h	1	1	ButtonL3,ButtonB	-0.5	6
h	1	1	ButtonL3	0.5	0
h	1	1	ButtonL3,ButtonL1	0	7
h	1	1	ButtonL3,ButtonL1	-0.5	7
h	1	1	ButtonL3	0.5	0
h	1	1	ButtonL3,ButtonR1	0	-1
h	1	1	ButtonL3,ButtonR1	-0.5	-1
h	1	1	ButtonL3	0.5	0
h	1	1	ButtonL3	0	0
h	1	1	ButtonL3,DPadUp,ButtonY	0	1
h	1	1	-	0	.
h	1	1	ButtonL3	0	0
h	1	1	ButtonL3	0	0
h	1	1	ButtonL3,ButtonR1	0	-1
h	1	1	ButtonL3	0	0
sequential	1	1	ButtonL3	0	.
sequential	1	1	ButtonL3,DPadRight,ButtonY	0	up
sequential	1	1	ButtonL3,DPadRight,ButtonY	0	.
sequential	1	1	ButtonL3	0	.
sequential	1	1	ButtonL3,ButtonX	0	down
]=]

    local R=require("./Receiver")
    local readers,n={},0
    for line in (data .. "\n"):gmatch("([^\n]+)\n") do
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