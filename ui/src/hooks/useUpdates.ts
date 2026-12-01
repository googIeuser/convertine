import { invoke } from '@tauri-apps/api/core';
import { useCallback, useEffect, useRef, useState } from 'react';

type Release = {
  tag_name: string;
  html_url: string;
  update_available: boolean;
  installable: boolean;
};

export function useUpdates(enabled: boolean) {
  const [release, setRelease] = useState<Release>();
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const inFlight = useRef<Promise<void> | null>(null);

  const check = useCallback(() => {
    if (inFlight.current) return inFlight.current;
    setChecking(true);
    const request = invoke<Release>('update_check')
      .then(setRelease)
      .finally(() => {
        inFlight.current = null;
        setChecking(false);
      });
    inFlight.current = request;
    return request;
  }, []);

  useEffect(() => {
    if (!enabled) return;
    const automatic = () => void check().catch(() => undefined);
    const startup = window.setTimeout(automatic, 3000);
    const periodic = window.setInterval(automatic, 6 * 60 * 60 * 1000);
    return () => {
      window.clearTimeout(startup);
      window.clearInterval(periodic);
    };
  }, [enabled, check]);

  async function install() {
    if (!release?.installable || installing) return;
    setInstalling(true);
    try {
      await invoke('update_install', { version: release.tag_name });
    } finally {
      setInstalling(false);
    }
  }

  return { release, checking, installing, check, install };
}

export type Updates = ReturnType<typeof useUpdates>;
