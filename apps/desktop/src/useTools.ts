import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Board } from "./model/projects";
import type { Discovery } from "./model/tools";

export function useTools(board: Board) {
  const [data, setData] = useState<Discovery>();
  const [version, setVersion] = useState(0);
  useEffect(() => {
    let active = true;
    invoke<Discovery>("discover_tools")
      .then((result) => {
        if (active) setData(result);
      })
      .catch((e) => {
        if (active) setData({ resources: [], skills: [], warnings: [String(e)] });
      });
    return () => {
      active = false;
    };
  }, [version]);
  const found =
    data?.resources.filter(
      (r) =>
        !board.resources.some(
          (known) =>
            known.id === r.id ||
            (known.kind === r.kind && known.target.toLowerCase() === r.target.toLowerCase()),
        ),
    ) ?? [];
  const tools = [...board.resources, ...found];
  return {
    tools,
    found,
    loading: !data,
    warnings: data?.warnings ?? [],
    skills: data?.skills ?? [],
    scan: () => {
      setData(undefined);
      setVersion((v) => v + 1);
    },
  };
}
