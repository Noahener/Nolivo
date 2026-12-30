import { useCallback, useEffect, useState } from "react";
import { useApp } from "../context";

/** Loads data from the core; ignores answers that arrive after a newer request. */
export function useLoad<T>(load: () => Promise<T>, initial: T) {
  const { fail } = useApp();
  const [data, setData] = useState<T>(initial);
  const [loaded, setLoaded] = useState(false);
  const [failed, setFailed] = useState(false);
  const [version, setVersion] = useState(0);

  useEffect(() => {
    let current = true;
    load().then(
      (value) => {
        if (!current) return;
        setData(value);
        setLoaded(true);
        setFailed(false);
      },
      (error) => {
        if (!current) return;
        setFailed(true);
        fail(error);
      },
    );
    return () => {
      current = false;
    };
  }, [load, version, fail]);

  const reload = useCallback(() => {
    setFailed(false);
    setVersion((v) => v + 1);
  }, []);
  return { data, loaded, failed, reload };
}
