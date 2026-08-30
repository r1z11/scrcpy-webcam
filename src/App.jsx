import React, { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';

export default function App() {
    const [devices, setDevices] = useState([]);
    const [selectedDevice, setSelectedDevice] = useState('');
    const [resolution, setResolution] = useState('1920x1080');
    const [fps, setFps] = useState('30');
    const [v4l2Sink, setV4l2Sink] = useState('/dev/video0');
    const [status, setStatus] = useState('Idle');
    const [isRunning, setIsRunning] = useState(false);

    const fetchDevices = async () => {
        try {
            const devList = await invoke('get_adb_devices');
            setDevices(devList);
            if (devList.length > 0 && !selectedDevice) {
                setSelectedDevice(devList[0]);
            }
        } catch (err) {
            setStatus(`ADB Error: ${err}`);
        }
    };

    useEffect(() => {
        fetchDevices();
    }, []);

    const handleStart = async () => {
        if (!selectedDevice) {
            setStatus('Error: No device selected');
            return;
        }
        try {
            setStatus('Launching scrcpy...');
            const res = await invoke('start_scrcpy', {
                deviceId: selectedDevice,
                resolution,
                fps,
                v4l2Sink,
            });
            setStatus(res);
            setIsRunning(true);
        } catch (err) {
            setStatus(`Failed to start: ${err}`);
        }
    };

    const handleStop = async () => {
        try {
            const res = await invoke('stop_scrcpy');
            setStatus(res);
            setIsRunning(false);
        } catch (err) {
            setStatus(`Error stopping: ${err}`);
        }
    };

    return (
        <div style={{ padding: '20px', fontFamily: 'sans-serif', maxWidth: '450px' }}>
            <h2>Scrcpy Camera Controller</h2>

            <div style={{ marginBottom: '15px' }}>
                <label>ADB Device: </label>
                <select
                    value={selectedDevice}
                    onChange={(e) => setSelectedDevice(e.target.value)}
                    disabled={isRunning}
                >
                    {devices.map((d) => (
                        <option key={d} value={d}>{d}</option>
                    ))}
                </select>
                <button onClick={fetchDevices} disabled={isRunning} style={{ marginLeft: '8px' }}>
                    Refresh
                </button>
            </div>

            <div style={{ marginBottom: '10px' }}>
                <label>Resolution: </label>
                <select value={resolution} onChange={(e) => setResolution(e.target.value)} disabled={isRunning}>
                    <option value="1920x1080">1080p (1920x1080)</option>
                    <option value="1280x720">720p (1280x720)</option>
                    <option value="640x480">480p (640x480)</option>
                </select>
            </div>

            <div style={{ marginBottom: '10px' }}>
                <label>Frame Rate (FPS): </label>
                <select value={fps} onChange={(e) => setFps(e.target.value)} disabled={isRunning}>
                    <option value="60">60 FPS</option>
                    <option value="30">30 FPS</option>
                    <option value="15">15 FPS</option>
                </select>
            </div>

            <div style={{ marginBottom: '20px' }}>
                <label>v4l2 Sink Device: </label>
                <input
                    type="text"
                    value={v4l2Sink}
                    onChange={(e) => setV4l2Sink(e.target.value)}
                    disabled={isRunning}
                />
            </div>

            <div>
                {!isRunning ? (
                    <button onClick={handleStart} style={{ padding: '8px 16px', background: '#22c55e', color: '#fff', border: 'none', borderRadius: '4px' }}>
                        Start Camera Stream
                    </button>
                ) : (
                    <button onClick={handleStop} style={{ padding: '8px 16px', background: '#ef4444', color: '#fff', border: 'none', borderRadius: '4px' }}>
                        Stop Stream
                    </button>
                )}
            </div>

            <div style={{ marginTop: '20px', padding: '10px', background: '#f3f4f6', borderRadius: '4px' }}>
                <strong>Status:</strong> {status}
            </div>
        </div>
    );
}