import React, { useState, useEffect } from 'react';
import { greet, startGateway, stopGateway, getGatewayStatus, getAppDataDir, getHomeDir } from '../lib/tauri-api';

const TestTauri: React.FC = () => {
  const [testResults, setTestResults] = useState<Record<string, string>>({});
  
  useEffect(() => {
    const runTests = async () => {
      try {
        // Test basic greeting
        const greeting = await greet('ClawX');
        setTestResults(prev => ({ ...prev, greeting }));
        
        // Test directory paths
        const appDataDir = await getAppDataDir();
        setTestResults(prev => ({ ...prev, appDataDir }));
        
        const homeDir = await getHomeDir();
        setTestResults(prev => ({ ...prev, homeDir }));
        
        // Test gateway status
        const gatewayStatus = await getGatewayStatus();
        setTestResults(prev => ({ ...prev, gatewayStatus }));
        
      } catch (error) {
        console.error('Test failed:', error);
        setTestResults(prev => ({ ...prev, error: error instanceof Error ? error.message : 'Unknown error' }));
      }
    };
    
    runTests();
  }, []);
  
  return (
    <div className="p-6">
      <h1 className="text-2xl font-bold mb-4">Tauri Integration Test</h1>
      <div className="space-y-2">
        {Object.entries(testResults).map(([key, value]) => (
          <div key={key} className="bg-gray-100 p-2 rounded">
            <strong>{key}:</strong> {value}
          </div>
        ))}
      </div>
      
      <div className="mt-4 space-x-2">
        <button 
          onClick={() => startGateway().then(status => alert(`Gateway started: ${status}`))}
          className="px-4 py-2 bg-green-500 text-white rounded"
        >
          Start Gateway
        </button>
        <button 
          onClick={() => stopGateway().then(status => alert(`Gateway stopped: ${status}`))}
          className="px-4 py-2 bg-red-500 text-white rounded"
        >
          Stop Gateway
        </button>
      </div>
    </div>
  );
};

export default TestTauri;