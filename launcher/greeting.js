export function partOfDay(hour) {
  if (hour >= 5 && hour < 12) return "morning";
  if (hour >= 12 && hour < 18) return "afternoon";
  return "evening";
}

export function greeting(hour, name) {
  const hello = `Good ${partOfDay(hour)}`;
  const trimmed = typeof name === "string" ? name.trim() : "";
  return trimmed ? `${hello}, ${trimmed}` : hello;
}
