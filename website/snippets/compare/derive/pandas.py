(employees
  .assign(bonus=lambda d: d.salary * 0.1,
          total=lambda d: d.salary + d.bonus)
  [["name", "total"]])
