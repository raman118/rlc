local dropped = nil
mp.observe_property('frame-drop-count', 'number', function(_, value)
    if value ~= nil then dropped = value end
end)
mp.register_event('end-file', function()
    mp.msg.info('RLC_BENCH drops=' .. (dropped or -1))
end)

local ready = false
mp.observe_property('video-params', 'native', function(_, value)
    if value ~= nil and not ready then
        ready = true
        mp.msg.info('RLC_BENCH first_decoded_frame_ready')
    end
end)
