(employees
  .sort_values("salary",
               ascending=False)
  .head(3)
  [["name", "salary"]])
