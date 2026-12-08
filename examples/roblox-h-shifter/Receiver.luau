-- One receiver per explicitly selected controller; input is an atomic gamepad snapshot.
local M = {}
local gears = {"DPadUp","DPadDown","DPadLeft","DPadRight","ButtonA","ButtonB","ButtonL1","ButtonR1"}
function M.new(slot, mode, clutch)
    assert(slot ~= nil and (mode=="h" or mode=="sequential" or mode=="automatic"))
    if clutch then assert(type(clutch.released)=="number" and type(clutch.pressed)=="number" and clutch.pressed ~= clutch.released) end
    local armed, previous, lastGear = false, nil, nil
    return function(frame)
        if frame.slot ~= slot then return nil end -- unrelated controller, never reset existing state
        if not frame.connected or mode=="automatic" then
            armed,previous,lastGear=false,nil,nil
            return {valid=false}
        end
        local b=frame.buttons
        local out={valid=false}
        local y=frame.clutch
        if clutch and type(y)=="number" and y==y and math.abs(y)<math.huge then
            out.clutch=math.max(0,math.min(1,(y-clutch.released)/(clutch.pressed-clutch.released)))
        end
        if mode=="h" then
            if not b.ButtonL3 then armed,lastGear=false,nil; return out end
            local gear=0
            for i,key in ipairs(gears) do
                if b[key] then
                    if gear~=0 then armed,lastGear=false,nil; return out end
                    gear=i==8 and -1 or i
                end
            end
            if gear==0 then armed=true end -- gate held on connect must return to neutral first
            if not armed then return out end
            out.valid,out.gear=true,gear
            if lastGear~=gear then out.request=gear end
            lastGear=gear
        else
            local up,down=not not b.ButtonY,not not b.ButtonX
            local bits=(up and 1 or 0)+(down and 2 or 0)
            if bits==0 then armed=true end
            if bits==3 then armed=false end
            if armed and previous==0 and (bits==1 or bits==2) then
                out.request=up and "up" or "down"
            end
            previous=bits
            out.valid=armed
        end
        return out
    end
end
return M
