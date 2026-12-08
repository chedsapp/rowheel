local R=require("./Receiver")
local shift=require("./TransmissionExample")
local n=0
local function eq(a,b,label) n=n+1; assert(a==b,(label or "").." expected "..tostring(b).." got "..tostring(a)) end
local c={released=-1,pressed=1}
local keys={"DPadUp","DPadDown","DPadLeft","DPadRight","ButtonA","ButtonB","ButtonL1","ButtonR1"}
local function f(keys_,y,slot,conn)
    local b={}
    for _,k in ipairs(keys_ or {}) do b[k]=true end
    return {buttons=b,slot=slot or 1,connected=conn~=false,clutch=y}
end
local function h(keys_,y)
    local frame=f(keys_,y)
    frame.buttons.ButtonL3=true
    return frame
end
local rx=R.new(1,"h",c)
eq(rx(h({keys[1]})).valid,false)
eq(rx(h({})).gear,0)
for i,k in ipairs(keys) do
    local gear=i==8 and -1 or i
    eq(rx(h({k},1)).request,gear)
    eq(rx(h({k},1)).request,nil)
    eq(rx(h({},1)).gear,0)
end
for i=1,8 do for j=i+1,8 do
    eq(rx(h({keys[i],keys[j]})).valid,false)
    eq(rx(h({keys[i]})).valid,false)
    eq(rx(h({})).gear,0)
end end
eq(rx(f({},nil,2)),nil)
eq(rx(f({},1,1,false)).valid,false)
eq(rx(h({keys[2]})).valid,false)
eq(rx(h({})).gear,0)
eq(rx(f({keys[2]})).valid,false)
eq(rx(h({keys[2]})).valid,false)
eq(rx(h({},1)).request,0)
eq(shift(0,rx(h({keys[1]},-1)),0),0)
eq(shift(1,rx(h({},0)),0),0)
eq(shift(0,rx(h({keys[1]},1)),0),1)
eq(shift(1,rx(h({},1)),0),0)
eq(shift(0,rx(h({keys[8]},1)),20),0)
eq(shift(0,rx(h({},1)),0),0)
eq(shift(0,rx(h({keys[8]},1)),0),-1)
eq(rx(h({},0/0)).clutch,nil)
eq(rx(h({},0)).clutch,0.5)
eq(rx(h({},4)).clutch,1)
eq(R.new(1,"h",{released=1,pressed=-1})(h({},-1)).clutch,1)
eq(R.new(1,"h")(h({},1)).clutch,nil)
eq(rx(h({"ButtonY","ButtonX"})).gear,0)
local s=R.new(1,"sequential")
eq(s(f({"ButtonY"})).request,nil)
eq(s(f({})).valid,true)
eq(s(f({"ButtonY"})).request,"up")
eq(s(f({"ButtonY"})).request,nil)
eq(s(f({"ButtonY","ButtonX"})).valid,false)
eq(s(f({"ButtonX"})).request,nil)
eq(s(f({})).valid,true)
eq(s(f({"ButtonX"})).request,"down")
eq(s(f({},nil,1,false)).valid,false)
eq(s(f({"ButtonX"})).request,nil)
eq(s(f({})).valid,true)
eq(s(h({keys[1]})).request,nil)
eq(R.new(1,"automatic")(h({keys[1]},1)).valid,false)
print("PASS: "..n.." receiver + example policy assertions")
