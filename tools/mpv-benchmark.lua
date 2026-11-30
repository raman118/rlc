local dropped = nil
mp.observe_property('frame-drop-count', 'number', function(_, value)
    if value ~= nil then dropped = value end
end)
mp.register_event('end-file', function()
    mp.msg.info('RLC_BENCH drops=' .. (dropped or -1))
end)
