import { useEffect, useState } from "react";
import { readFile } from "../../api/library";

/** The checked bytes of a stored file, or why they could not be had. */
export function useBytes(id: string) {
  const [state, setState] = useState<{ data?: ArrayBuffer; error?: unknown }>({});
  useEffect(() => {
    let current = true;
    setState({});
    readFile(id).then(
      (data) => current && setState({ data }),
      (error) => current && setState({ error }),
    );
    return () => {
      current = false;
    };
  }, [id]);
  return state;
}
