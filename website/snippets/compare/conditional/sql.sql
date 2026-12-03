SELECT *,
  CASE
    WHEN salary > 100000 THEN 'senior'
    WHEN salary > 50000 THEN 'mid'
    ELSE 'junior'
  END AS band
FROM employees;
