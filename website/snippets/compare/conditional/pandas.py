employees.assign(band=np.select(
  [employees.salary > 100000,
   employees.salary > 50000],
  ["senior", "mid"],
  default="junior"))
