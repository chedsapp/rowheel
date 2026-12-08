-- Call poll() once per input update on the client. Instantiate with an explicitly chosen slot.
local Receiver=require(script.Parent.Receiver)
local UIS=game:GetService("UserInputService")
return function(slot,mode,clutch)
    local sample=Receiver.new(slot,mode,clutch)
    local function down()
        return sample({slot=slot,connected=false})
    end
    local disconnect=UIS.GamepadDisconnected:Connect(function(id)
        if id==slot then down() end
    end)
    return function()
        if not UIS:GetGamepadConnected(slot) then return down() end
        local b,y={},nil
        for _,i in ipairs(UIS:GetGamepadState(slot)) do
            if i.KeyCode==Enum.KeyCode.Thumbstick1 then y=i.Position.Y
            elseif i.UserInputState==Enum.UserInputState.Begin or i.Position.Z>0.5 then b[i.KeyCode.Name]=true end
        end
        return sample({slot=slot,connected=true,buttons=b,clutch=y})
    end,function() disconnect:Disconnect() end
end
