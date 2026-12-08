-- Illustrative drivetrain policy, not part of the transport. Speed is m/s.
return function(gear,out,speed)
    if not out or not out.valid or out.request==nil then return gear end
    local desired=out.request
    if desired=="up" then return math.min(7, gear+1) end
    if desired=="down" then return math.max(0, gear-1) end
    if desired==0 then return 0 end
    if (out.clutch or 0)<=0.75 or (desired==-1 and math.abs(speed)>1) then return gear end
    return desired
end
